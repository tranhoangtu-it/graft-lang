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
use crate::link::Os;
use crate::lower::{self, FindItem, Made};
use crate::par::{par_map, par_spread};
use crate::types::Ty;

use units::Units;

type Res<X> = Result<X, String>;

/// Below this many functions one thread does it all.
const PARALLEL_MIN: usize = 8;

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
    let t0 = std::time::Instant::now();
    let mut units = Units::default();
    let mut tables: HashMap<String, FnCode> = HashMap::new();
    let mut seen: HashSet<Instance> = HashSet::new();
    let reporters = [INDEX_ERROR, DIVIDE_ERROR].map(|name| Instance::Fn(name, &[]));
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
        let made = map(&wave, |i| lower::lower_instance(*i, os, sigs, find, false))?;
        let mut next = Vec::new();
        for made in made {
            match made {
                Made::Function(mut made) => {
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
    let t1 = std::time::Instant::now();
    units.study(shown.map(|(_, name)| name.as_str()));
    if std::env::var("GRAFT_TIMES").is_ok() {
        eprintln!("lower {:?} study {:?}", t1 - t0, t1.elapsed());
    }
    let first = start.map_or_else(|| entry.to_string(), Instance::symbol);
    let roots = closure::ALWAYS.map(Instance::symbol);
    let roots = roots
        .iter()
        .chain([&first])
        .filter_map(|name| units.find(name));
    let roots: Vec<u32> = roots.collect();
    // What a function calls in the end is known when its code is there.
    let made = par_spread(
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
    let t0 = std::time::Instant::now();
    let r = compile_unit_(units, unit);
    if std::env::var("GRAFT_TIMES").is_ok() {
        eprintln!(
            "{:>8} us  {}",
            t0.elapsed().as_micros(),
            units.all[unit as usize].func.symbol
        );
    }
    r
}
fn compile_unit_(units: &Units, unit: u32) -> Res<FnCode> {
    if !units.all[unit as usize].is_at_the_end {
        let fast = fast_unit(units, unit);
        if fast.is_ok() || cfg!(debug_assertions) {
            return fast;
        }
    }
    let mut code = codegen::gen_fn(&units.whole(unit))?;
    let own = &units.all[unit as usize];
    (code.file, code.line) = (own.file, own.line);
    Ok(code)
}

fn fast_unit(units: &Units, unit: u32) -> Res<FnCode> {
    let mut t = std::time::Instant::now();
    let mut times: Vec<(&str, u128)> = Vec::new();
    let mut g = build::graph(units, unit)?;
    times.push(("build", t.elapsed().as_micros()));
    t = std::time::Instant::now();
    let n0 = g.insts.len();
    let b0 = g.blocks.len();
    let checked = |g: &graph::Graph, pass: &str| match cfg!(debug_assertions)
        || on("noverify") && std::env::var("GRAFT_DUMP").is_ok()
    {
        true => verify::verify(g, pass).inspect_err(|_| {
            if let Ok(dir) = std::env::var("GRAFT_DUMP") {
                let mut out = String::new();
                for b in g.order() {
                    let block = &g.blocks[b as usize];
                    out += &format!("b{b} depth {} from {:?}\n", block.depth, block.preds);
                    for v in &block.insts {
                        let mut read = Vec::new();
                        g.reads(*v, &mut |a| read.push(a));
                        out += &format!("  v{v} = {:?} {read:?}\n", g.op(*v));
                    }
                    out += &format!("  {:?}\n", block.end);
                }
                let _ = std::fs::write(format!("{dir}/wrong.txt"), out);
            }
        }),
        false => Ok(()),
    };
    g.settle();
    simplify::prune(&mut g);
    checked(&g, "building")?;
    let mut is_new = true;
    for _ in 0..MAX_PROMOTIONS {
        if !is_new {
            break;
        }
        is_new = on("promote") && promote::promote(&mut g);
    }
    simplify::simplify(&mut g);
    times.push(("promote", t.elapsed().as_micros()));
    t = std::time::Instant::now();
    checked(&g, "promotion")?;
    if on("thread") && thread::thread(&mut g) {
        simplify::simplify(&mut g);
        checked(&g, "threading")?;
    }
    times.push(("thread", t.elapsed().as_micros()));
    t = std::time::Instant::now();
    if on("choose") {
        if choose::choose(&mut g) {
            simplify::simplify(&mut g);
        }
        checked(&g, "choosing")?;
    }
    times.push(("choose", t.elapsed().as_micros()));
    t = std::time::Instant::now();
    if on("hoist") {
        loops::hoist(&mut g, units);
        checked(&g, "hoisting")?;
    }
    times.push(("hoist", t.elapsed().as_micros()));
    t = std::time::Instant::now();
    if on("narrow") {
        range::narrow(&mut g);
    }
    g.sweep();
    times.push(("narrow", t.elapsed().as_micros()));
    t = std::time::Instant::now();
    let shape = select::shape(&mut g, units);
    times.push(("shape", t.elapsed().as_micros()));
    t = std::time::Instant::now();
    let lives = live::lives(&g, &shape);
    times.push(("lives", t.elapsed().as_micros()));
    t = std::time::Instant::now();
    let places = registers::places(&g, &shape, lives);
    times.push(("places", t.elapsed().as_micros()));
    t = std::time::Instant::now();
    let code = emit::emit(&g, &shape, &places, units, unit)?;
    times.push(("emit", t.elapsed().as_micros()));
    t = std::time::Instant::now();
    if let Ok(dir) = std::env::var("GRAFT_DUMP") {
        let name: String = code
            .name
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '_' })
            .collect();
        let _ = std::fs::write(format!("{dir}/{name}.bin"), &code.code);
        let _ = std::fs::write(format!("{dir}/{name}.txt"), show(&g, &shape, &places));
    }
    let _ = t;
    if std::env::var("GRAFT_TIMES").is_ok() {
        eprintln!(
            "  {} insts {n0} blocks {b0} -> {} {} {times:?}",
            code.name,
            g.insts.len(),
            g.blocks.len()
        );
    }
    Ok(code)
}
fn on(pass: &str) -> bool {
    !std::env::var("GRAFT_OFF").is_ok_and(|v| v.contains(pass))
}

fn show(g: &graph::Graph, shape: &select::Shape, places: &registers::Places) -> String {
    let mut out = String::new();
    for b in &shape.order {
        let block = &g.blocks[*b as usize];
        out += &format!("b{b} depth {} from {:?}\n", block.depth, block.preds);
        for v in &block.insts {
            let mut read = Vec::new();
            g.reads(*v, &mut |a| {
                read.push(match g.constant(a) {
                    Some(c) => format!("#{c}"),
                    None if g.op(a).is_free() => format!("{:?}", g.op(a)),
                    None => format!("v{a}"),
                })
            });
            out += &format!(
                "  v{v} = {:?} {} {}{:?}\n",
                g.op(*v),
                read.join(" "),
                if shape.folded[*v as usize] {
                    "(part) "
                } else {
                    ""
                },
                places.of[*v as usize]
            );
        }
        out += &format!("  {:?}\n", block.end);
    }
    out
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
        .flat_map(|t| t.kids.iter().filter(|m| m.kind == Kind::Fn))
        .map(|m| m.val.as_str())
        .collect();
    let is_asked =
        |name: &str| own_part(name) != last_part(name) && asked.contains(last_part(name));
    let implied = index.iter().filter(|(n, _)| is_implied(n) || is_asked(n));
    pending.extend(implied.map(|(_, i)| *i));
    while let Some(i) = pending.pop() {
        if !std::mem::replace(&mut reached[i], true) {
            let mut names = Vec::new();
            calls(&items[i], &mut names);
            pending.extend(names.iter().filter_map(|n| index.get(n)));
        }
    }
    reached
}
