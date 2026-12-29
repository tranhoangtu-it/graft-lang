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
use crate::codegen::{FnCode, DIVIDE_ERROR, INDEX_ERROR};
use crate::defs::{is_implied, Signatures};
use crate::instance::Instance;
use crate::link::Os;
use crate::lower::{self, FindItem, Made};
use crate::par::par_map;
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
                Made::Table(code) => {
                    tables.insert(code.name.clone(), code);
                }
            }
        }
        closure::ends(&next)?;
        wave = next;
    }
    units.study();
    let first = start.map_or_else(|| entry.to_string(), Instance::symbol);
    let roots = closure::ALWAYS.map(Instance::symbol);
    let roots = roots
        .iter()
        .chain([&first])
        .filter_map(|name| units.find(name));
    let mut pending: Vec<u32> = roots.collect();
    let mut wanted: HashSet<u32> = pending.iter().copied().collect();
    let mut codes: Vec<FnCode> = Vec::new();
    while !pending.is_empty() {
        let made = map(&pending, |unit| compile_unit(&units, *unit))?;
        pending.clear();
        for code in &made {
            for name in emit::named(&code.relocs) {
                if let Some(unit) = units.find(name).filter(|u| wanted.insert(*u)) {
                    pending.push(unit);
                } else if let Some(table) = tables.remove(name) {
                    codes.push(table);
                }
            }
        }
        codes.extend(made);
    }
    Ok(codes)
}

/// A block of the frame can hold the address of another one.
const MAX_PROMOTIONS: usize = 4;

fn compile_unit(units: &Units, unit: u32) -> Res<FnCode> {
    let mut g = build::graph(units, unit)?;
    let checked = |g: &graph::Graph, pass: &str| match cfg!(debug_assertions) || on("noverify") && std::env::var("GRAFT_DUMP").is_ok() {
        true => verify::verify(g, pass).inspect_err(|_| if let Ok(dir) = std::env::var("GRAFT_DUMP") {
            let mut out = String::new();
            for b in g.order() {
                let block = &g.blocks[b as usize];
                out += &format!("b{b} depth {} from {:?}\n", block.depth, block.preds);
                for v in &block.insts { let mut read = Vec::new(); g.reads(*v, &mut |a| read.push(a)); out += &format!("  v{v} = {:?} {read:?}\n", g.op(*v)); }
                out += &format!("  {:?}\n", block.end);
            }
            let _ = std::fs::write(format!("{dir}/wrong.txt"), out);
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
    checked(&g, "promotion")?;
    if on("thread") && thread::thread(&mut g) {
        simplify::simplify(&mut g);
        checked(&g, "threading")?;
    }
    if on("choose") {
        choose::choose(&mut g);
        simplify::simplify(&mut g);
        checked(&g, "choosing")?;
    }
    if on("hoist") {
        loops::hoist(&mut g, units);
        checked(&g, "hoisting")?;
    }
    if on("narrow") {
        range::narrow(&mut g);
    }
    g.sweep();
    let shape = select::shape(&mut g, units);
    let lives = live::lives(&g, &shape);
    let places = registers::places(&g, &shape, lives);
    let code = emit::emit(&g, &shape, &places, units, unit)?;
    if let Ok(dir) = std::env::var("GRAFT_DUMP") {
        let name: String = code.name.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
        let _ = std::fs::write(format!("{dir}/{name}.bin"), &code.code);
        let _ = std::fs::write(format!("{dir}/{name}.txt"), show(&g, &shape, &places));
    }
    Ok(code)
}
fn on(pass: &str) -> bool { !std::env::var("GRAFT_OFF").is_ok_and(|v| v.contains(pass)) }

fn show(g: &graph::Graph, shape: &select::Shape, places: &registers::Places) -> String {
    let mut out = String::new();
    for b in &shape.order {
        let block = &g.blocks[*b as usize];
        out += &format!("b{b} depth {} from {:?}\n", block.depth, block.preds);
        for v in &block.insts {
            let mut read = Vec::new();
            g.reads(*v, &mut |a| read.push(match g.constant(a) { Some(c) => format!("#{c}"), None if g.op(a).is_free() => format!("{:?}", g.op(a)), None => format!("v{a}") }));
            out += &format!("  v{v} = {:?} {} {}{:?}\n", g.op(*v), read.join(" "), if shape.folded[*v as usize] { "(part) " } else { "" }, places.of[*v as usize]);
        }
        out += &format!("  {:?}\n", block.end);
    }
    out
}

/// The items of a checked project without the functions that a program which starts with
/// `entry` never gets to.
pub fn program(items: &[Node], entry: &str) -> Vec<Node> {
    drop_unreachable(items.to_vec(), entry)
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

/// The items without the functions no call chain from `entry` reaches.
fn drop_unreachable(items: Vec<Node>, entry: &str) -> Vec<Node> {
    let index: HashMap<&str, usize> = items
        .iter()
        .enumerate()
        .filter(|(_, n)| n.kind == Kind::Fn)
        .map(|(i, n)| (n.val.as_str(), i))
        .collect();
    let Some(&start) = index.get(entry) else {
        return items;
    };
    // What printing, comparing and making a value of the type calls, which no code names.
    let mut reached = HashSet::new();
    let mut pending = vec![start];
    pending.extend(index.iter().filter(|(n, _)| is_implied(n)).map(|(_, i)| *i));
    while let Some(i) = pending.pop() {
        if reached.insert(i) {
            let mut names = Vec::new();
            calls(&items[i], &mut names);
            pending.extend(names.iter().filter_map(|n| index.get(n)));
        }
    }
    items
        .into_iter()
        .enumerate()
        .filter(|(i, n)| n.kind != Kind::Fn || reached.contains(i))
        .map(|(_, n)| n)
        .collect()
}
