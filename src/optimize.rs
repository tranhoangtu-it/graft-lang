//! The release tier: `graft build --release` takes longer to compile and gives faster code.
//!
//! Lowering is the same as in a development build. After it the whole program is there at once
//! (`units.rs`), each function becomes a graph with the functions it calls put in place of the
//! calls where that is worth it (`build.rs`, `memory.rs`, `fold.rs`), and the values of the
//! graph get registers (`select.rs`, `live.rs`, `registers.rs`) and become code (`emit.rs`).
//!
//! What a program prints and how it ends stays the same, and so does what it says when it
//! stops because of an error: both tiers run the same random programs against the reference
//! interpreter.

mod build;
mod choose;
mod emit;
mod fold;
mod graph;
mod live;
mod loops;
mod memory;
mod promote;
mod range;
mod registers;
mod select;
mod simplify;
mod thread;
mod units;
mod verify;

use std::collections::{HashMap, HashSet};

use crate::ast::{Kind, Node};
use crate::closure;
use crate::codegen::{self, FnCode, DIVIDE_ERROR, INDEX_ERROR};
use crate::defs::{is_implied, last_part, own_part, Signatures};
use crate::instance::Instance;
use crate::link::{Os, THREAD_MAIN};
use crate::lower::{self, FindItem, Made, Mode};
use crate::par::{cores, par_map, par_spread};
use crate::types::Ty;

use graph::Graph;
use units::Units;

type Res<X> = Result<X, String>;

/// Below this many functions one thread does it all: on a busy machine it takes longer to wait
/// for a thread that was just started.
const PARALLEL_MIN: usize = 128;

fn map<T: Sync, X: Send>(all: &[T], f: impl Fn(&T) -> Res<X> + Sync) -> Res<Vec<X>> {
    if all.len() < PARALLEL_MIN {
        return all.iter().map(f).collect();
    }
    par_map(all, f).into_iter().collect()
}

/// Machine code for a whole program that starts with `entry`, which `start` is around, if
/// anything.
pub(crate) fn compile(
    os: Os,
    items: &[Node],
    sigs: &Signatures,
    find: FindItem<'_>,
    start: Option<Instance>,
    entry: &str,
) -> Res<Vec<FnCode>> {
    let mut units = Units::default();
    let mut tables: HashMap<String, FnCode> = HashMap::new();
    let mut seen: HashSet<Instance> = HashSet::new();
    let reporters = [INDEX_ERROR, DIVIDE_ERROR].map(|name| Instance::Fn(name, &[]));
    // What is lowered in another way when the program has threads.
    let mut aware: Vec<Instance> = Vec::new();
    let mut mode = Mode {
        threads: false,
        is_hot: false,
    };
    let mut wave: Vec<Instance> = start.into_iter().chain(reporters).collect();
    wave.extend(closure::ALWAYS);
    wave.retain(|i| seen.insert(*i));
    let own = map(items, |item| lower::lower_item(item, sigs))?;
    for mut made in own.into_iter().flatten() {
        let needs = std::mem::take(&mut made.func.needs);
        wave.extend(needs.into_iter().filter(|i| seen.insert(*i)));
        units.add(made.func, made.file, made.line);
    }
    while !wave.is_empty() {
        if !mode.threads && wave.contains(&Instance::Fn(THREAD_MAIN, &[])) {
            mode.threads = true;
            wave.append(&mut aware);
        }
        let made = map(&wave, |i| lower::lower_instance(*i, os, mode, sigs, find))?;
        let mut next = Vec::new();
        for (instance, made) in wave.iter().zip(made) {
            match made {
                Made::Function(mut made) => {
                    if made.func.knows_threads {
                        aware.push(*instance);
                    }
                    let needs = std::mem::take(&mut made.func.needs);
                    next.extend(needs.into_iter().filter(|i| seen.insert(*i)));
                    units.add(made.func, made.file, made.line);
                }
                Made::Table(mut code) => {
                    let needs = std::mem::take(&mut code.needs);
                    next.extend(needs.into_iter().filter(|i| seen.insert(*i)));
                    tables.insert(code.name.clone(), code);
                }
            }
        }
        closure::ends(&next)?;
        wave = next;
    }
    let shown = tables.values().flat_map(|t| &t.functions);
    units.study(shown.map(|(_, name)| name.as_str()));
    let first = start.map_or_else(|| entry.to_string(), Instance::symbol);
    let roots = closure::ALWAYS.map(Instance::symbol);
    let roots = roots
        .iter()
        .map(String::as_str)
        .chain([first.as_str()])
        // Nobody calls it, and by it the linker knows that every thread has its own state.
        .chain(mode.threads.then_some(THREAD_MAIN))
        .filter_map(|name| units.find(name));
    let roots: Vec<u32> = roots.collect();
    // What a function calls in the end is known when its code is there.
    let workers = match units.all.len() < PARALLEL_MIN {
        true => 1,
        false => cores(),
    };
    let made = par_spread(
        workers,
        &roots,
        |unit| units.surely_called(unit),
        |unit| {
            let code = compile_unit(&units, unit);
            let next = code.iter().flat_map(|c| reached(c, &units, &tables).0);
            let next = next.collect();
            (code, next)
        },
    );
    gather(made, &roots, &units, tables)
}

/// The code of the functions that are called in the end, and the tables they use.
fn gather(
    made: Vec<(u32, Res<FnCode>)>,
    roots: &[u32],
    units: &Units,
    mut tables: HashMap<String, FnCode>,
) -> Res<Vec<FnCode>> {
    let mut wanted: HashSet<u32> = HashSet::new();
    let mut used: HashSet<String> = HashSet::new();
    let mut pending = roots.to_vec();
    while let Some(unit) = pending.pop() {
        if !wanted.insert(unit) {
            continue;
        }
        if let Ok(at) = made.binary_search_by_key(&unit, |(n, _)| *n) {
            if let Ok(code) = &made[at].1 {
                let (next, more) = reached(code, units, &tables);
                pending.extend(next);
                used.extend(more);
            }
        }
    }
    let codes = made.into_iter().filter(|(unit, _)| wanted.contains(unit));
    let mut codes = codes.map(|(_, code)| code).collect::<Res<Vec<FnCode>>>()?;
    let mut used: Vec<FnCode> = used.iter().filter_map(|name| tables.remove(name)).collect();
    used.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    codes.extend(used);
    Ok(codes)
}
/// The units the code of a function leads to, and the tables.
fn reached(
    code: &FnCode,
    units: &Units,
    tables: &HashMap<String, FnCode>,
) -> (Vec<u32>, Vec<String>) {
    let mut names: Vec<&str> = emit::named(&code.relocs).collect();
    let (mut found, mut used) = (Vec::new(), Vec::new());
    while let Some(name) = names.pop() {
        if let Some(unit) = units.find(name) {
            found.push(unit);
        } else if let Some(table) = tables.get(name).filter(|t| !used.contains(&t.name)) {
            // It can have the addresses of functions and of other tables.
            let inside = table.functions.iter().chain(&table.tables);
            names.extend(inside.map(|(_, name)| name.as_str()));
            used.push(table.name.clone());
        }
    }
    (found, used)
}

/// A block of the frame can hold the address of another one.
const MAX_PROMOTIONS: usize = 4;

/// The code of a unit. One that the passes make a mistake with is compiled as in a development
/// build instead, but not while the compiler itself is tested. So is what only runs once.
fn compile_unit(units: &Units, unit: u32) -> Res<FnCode> {
    let own = &units.all[unit as usize];
    if !own.is_at_the_end {
        let fast = fast_code(units, unit);
        if fast.is_ok() || cfg!(debug_assertions) {
            return fast;
        }
    }
    let mut code = codegen::gen_fn(&units.whole(unit))?;
    (code.file, code.line) = (own.file, own.line);
    Ok(code)
}

fn fast_code(units: &Units, unit: u32) -> Res<FnCode> {
    let mut g = build::graph(units, unit)?;
    improve(&mut g, units)?;
    let shape = select::shape(&mut g, units);
    let lives = live::lives(&g, &shape);
    let places = registers::places(&g, &shape, lives);
    let code = emit::emit(&g, &shape, &places, units, unit)?;
    Ok(code)
}

/// Runs the passes over the graph of a function.
fn improve(g: &mut Graph, units: &Units) -> Res<()> {
    let check = |g: &Graph, pass: &str| match cfg!(debug_assertions) {
        true => verify::verify(g, pass),
        false => Ok(()),
    };
    g.settle();
    simplify::prune(g);
    check(g, "building")?;
    for _ in 0..MAX_PROMOTIONS {
        if !promote::promote(g) {
            break;
        }
    }
    simplify::simplify(g);
    check(g, "promotion")?;
    if thread::thread(g) {
        simplify::simplify(g);
        check(g, "threading")?;
    }
    if choose::choose(g) {
        simplify::simplify(g);
        check(g, "choosing")?;
    }
    loops::hoist(g, units);
    range::narrow(g);
    g.sweep();
    // The last look is taken in every build: what is wrong here would be wrong code.
    verify::verify(g, "all passes")
}
/// The items of a checked project without the functions that a program which starts with
/// `entry` never gets to.
pub fn program(items: &[Node], entry: &str) -> Vec<Node> {
    let reached = reachable(items, entry);
    let is_wanted = |(i, n): &(usize, &Node)| n.kind != Kind::Fn || reached[*i];
    let wanted = items.iter().enumerate().filter(is_wanted);
    wanted.map(|(_, n)| n.clone()).collect()
}

/// The functions the code of `n` names.
fn calls(n: &Node, out: &mut Vec<&'static str>) {
    if let Some(Ty::Named(name, _)) = n.target.get() {
        out.push(name);
    }
    for k in &n.kids {
        calls(k, out);
    }
}

/// Whether an item has a type parameter that has to calculate, or is a trait of such.
fn has_numbers(item: &Node) -> bool {
    let is_one = |b: &Node| b.ty.get() == Some(crate::traits::NUMERIC);
    let params = crate::ast::type_params(item);
    let above = item.kids.first().filter(|_| item.kind == Kind::Trait);
    let mut bounds = params.iter().chain(above).flat_map(|p| &p.kids);
    bounds.any(is_one)
}

/// Which functions a chain of calls from `entry` can reach.
fn reachable(items: &[Node], entry: &str) -> Vec<bool> {
    let mut reached = vec![false; items.len()];
    let index: HashMap<&str, usize> = items
        .iter()
        .enumerate()
        .filter(|(_, n)| n.kind == Kind::Fn)
        .map(|(i, n)| (n.val.as_str(), i))
        .collect();
    let Some(&start) = index.get(entry) else {
        return vec![true; items.len()];
    };
    // What printing, comparing and making a value of the type calls, which no code names.
    let mut pending = vec![start];
    // The functions a trait asks for are found by the type of a value.
    let traits = items.iter().filter(|i| i.kind == Kind::Trait);
    let asked: HashSet<&str> = traits
        .flat_map(|t| {
            t.kids
                .iter()
                .filter(|m| matches!(m.kind, Kind::Fn | Kind::Const))
        })
        .map(|m| m.val.as_str())
        .collect();
    let is_asked = |name: &str| {
        let last = last_part(name);
        // The library calls these of a type with `impl Write` or `impl Read`.
        let of_streams = matches!(last, "write" | "flush" | "read");
        own_part(name) != last && (asked.contains(last) || of_streams)
    };
    // An operator between two values of a type parameter calls the function of the type.
    let calculates = items.iter().any(has_numbers);
    let is_operator = |name: &str| calculates && crate::check::is_for_operator(last_part(name));
    let implied = index
        .iter()
        .filter(|(n, _)| is_implied(n) || is_asked(n) || is_operator(n));
    pending.extend(implied.map(|(_, i)| *i));
    while let Some(i) = pending.pop() {
        if !std::mem::replace(&mut reached[i], true) {
            let mut names = Vec::new();
            calls(&items[i], &mut names);
            if names.contains(&crate::check::MADE_FROM) {
                // Which one it is follows from the type.
                let makes = |n: &str| last_part(n) == "from" || last_part(n).starts_with("from_");
                let all = index.iter().filter(|(n, _)| makes(n));
                pending.extend(all.map(|(_, i)| *i));
            }
            pending.extend(names.iter().filter_map(|n| index.get(n)));
        }
    }
    reached
}
