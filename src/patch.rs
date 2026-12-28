//! Structured patches: `replace`, `insert`, `delete` addressed by node path.
//! Every edit of an existing node must carry `expect_hash`, the hash the agent
//! read, so a patch made against stale code is rejected instead of misapplied.

use crate::ast::{
    category, locate_with, members, node_at, node_at_mut, Category, ItemFinder, Kind, Node,
};
use crate::defs::{last_part, module_of};
use crate::hash::to_hex;
use crate::json::{self, escape, Json};
use crate::parser::{in_module, parse_snippet, settle};

#[derive(Clone, Debug, PartialEq)]
pub struct PatchOp {
    pub op: String,
    pub at: String,
    pub expect_hash: Option<String>,
    pub index: Option<usize>,
    pub with: Option<String>,
}

impl PatchOp {
    pub fn replace(at: String, hash: u64, with: String) -> PatchOp {
        PatchOp {
            op: "replace".to_string(),
            at,
            expect_hash: Some(to_hex(hash)),
            index: None,
            with: Some(with),
        }
    }

    pub fn to_json(&self) -> String {
        let mut s = format!("{{\"op\":{},\"at\":{}", escape(&self.op), escape(&self.at));
        if let Some(h) = &self.expect_hash {
            s.push_str(&format!(",\"expect_hash\":{}", escape(h)));
        }
        if let Some(i) = self.index {
            s.push_str(&format!(",\"index\":{i}"));
        }
        if let Some(w) = &self.with {
            s.push_str(&format!(",\"with\":{}", escape(w)));
        }
        s.push('}');
        s
    }

    fn from_json(j: &Json) -> Result<PatchOp, String> {
        let op = j
            .get("op")
            .and_then(Json::as_str)
            .ok_or("patch op needs a string `op`")?;
        let at = j
            .get("at")
            .and_then(Json::as_str)
            .ok_or("patch op needs a string `at`")?;
        Ok(PatchOp {
            op: op.to_string(),
            at: at.to_string(),
            expect_hash: j
                .get("expect_hash")
                .and_then(Json::as_str)
                .map(str::to_string),
            index: j.get("index").and_then(Json::as_usize),
            with: j.get("with").and_then(Json::as_str).map(str::to_string),
        })
    }
}

/// Accepts a bare array of ops, one op object, `{"patch":[...]}`, one diagnostic
/// (`{"fix":{"patch":[...]}}`), or the whole `graft check` report (the first
/// diagnostic that has a fix is used), so output can be piped back as is.
pub fn parse_patch(src: &str) -> Result<Vec<PatchOp>, String> {
    ops_from_json(&json::parse(src)?)
}

/// Same as `parse_patch` for JSON that is already parsed.
pub fn ops_from_json(j: &Json) -> Result<Vec<PatchOp>, String> {
    let fix_ops = |d: &Json| {
        d.get("fix")
            .and_then(|f| f.get("patch"))
            .and_then(Json::as_arr)
            .map(<[Json]>::to_vec)
    };
    let list: Vec<Json> = if let Some(arr) = j.as_arr() {
        arr.to_vec()
    } else if let Some(arr) = j.get("patch").and_then(Json::as_arr) {
        arr.to_vec()
    } else if let Some(ops) = fix_ops(j) {
        ops
    } else if let Some(diags) = j.get("diagnostics").and_then(Json::as_arr) {
        diags
            .iter()
            .find_map(fix_ops)
            .ok_or_else(|| "the report has no diagnostic with a fix".to_string())?
    } else if j.get("op").is_some() {
        return Ok(vec![PatchOp::from_json(j)?]);
    } else {
        return Err("expected a patch: an array of ops, an op object, a diagnostic, or an `graft check` report".to_string());
    };
    list.iter().map(PatchOp::from_json).collect()
}

/// What an applied op changed in the item list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The contents of `items[i]` changed (a body edit, or the whole item replaced).
    Item(usize),
    /// An item was inserted at `items[i]`.
    Added(usize),
    /// The item that was at `items[i]` was removed.
    Removed(usize),
}

/// Applies the ops in order and returns the new item list. Nothing is mutated:
/// on any error the caller still has the original.
pub fn apply_all(items: &[Node], ops: &[PatchOp]) -> Result<Vec<Node>, String> {
    let mut cur = items.to_vec();
    for (i, op) in ops.iter().enumerate() {
        cur = apply(&cur, op).map_err(|e| format!("op {i} ({} at `{}`): {e}", op.op, op.at))?;
    }
    Ok(cur)
}

pub fn apply(items: &[Node], op: &PatchOp) -> Result<Vec<Node>, String> {
    let mut cur = items.to_vec();
    apply_in_place(&mut cur, op, &|items, name| {
        // A file read by itself does not know its module, a path into it may.
        let named = |name: &str| items.iter().position(|n| n.val == name);
        named(name).or_else(|| named(last_part(name)))
    })?;
    Ok(cur)
}

/// Applies one op to `items` directly. The op is validated before anything is
/// touched, so an `Err` leaves `items` as it was.
pub fn apply_in_place(
    items: &mut Vec<Node>,
    op: &PatchOp,
    find: ItemFinder<'_>,
) -> Result<Change, String> {
    match op.op.as_str() {
        "replace" => replace(items, op, find),
        "insert" => insert(items, op, find),
        "delete" => delete(items, op, find),
        other => Err(format!(
            "E0900 unknown patch op `{other}`; use replace, insert or delete"
        )),
    }
}

fn check_hash(node: &Node, op: &PatchOp) -> Result<(), String> {
    let want = op
        .expect_hash
        .as_deref()
        .ok_or_else(|| "E0901 expect_hash is required (read it with `graft tree`)".to_string())?;
    let have = to_hex(node.hash());
    if want == have {
        Ok(())
    } else {
        Err(format!("E0902 stale patch: expect_hash is {want} but the node hash is {have}; re-read the tree (to apply several fixes that change the same code use `graft fix`)"))
    }
}

fn snippet(op: &PatchOp) -> Result<&str, String> {
    op.with
        .as_deref()
        .ok_or_else(|| "E0903 `with` is required".to_string())
}

fn replace(items: &mut [Node], op: &PatchOp, find: ItemFinder<'_>) -> Result<Change, String> {
    let idx = locate_with(items, &op.at, find)?;
    let target = node_at(items, &idx);
    check_hash(target, op)?;
    let cat = category(target.kind).ok_or_else(|| {
        format!(
            "E0904 `{}` nodes cannot be replaced directly; replace their parent",
            target.kind.name()
        )
    })?;
    // An `if` or a `match` is a value unless it stands in a block.
    let in_block = |i: &[usize]| node_at(items, i).kind == Kind::Block;
    let is_value = cat == Category::Stmt && idx.len() >= 2 && !in_block(&idx[..idx.len() - 1]);
    let is_else = is_value && {
        let parent = node_at(items, &idx[..idx.len() - 1]);
        parent.kind == Kind::If && idx[idx.len() - 1] == 2
    };
    let cat = if is_value && !is_else {
        Category::Expr
    } else {
        cat
    };
    let mut new = parse_snippet(cat, snippet(op)?)
        .map_err(|e| format!("E0905 snippet does not parse: {}", e.msg))?;
    if is_else && !matches!(new.kind, Kind::Block | Kind::If) {
        return Err("E0909 the `else` part must be a block or an `if`".to_string());
    }
    if cat == Category::Item {
        new = in_module(new, module_of(&target.val));
    }
    *node_at_mut(items, &idx) = new;
    settle(&mut items[idx[0]]);
    Ok(Change::Item(idx[0]))
}

/// What a node has a list of, for the nodes that something can be added to or taken
/// from, and how many children come before it.
fn list_of(kind: Kind) -> Option<(Category, usize, &'static str)> {
    match kind {
        Kind::Block => Some((Category::Stmt, 0, "statements")),
        Kind::Match => Some((Category::Arm, 1, "arms")),
        Kind::Struct => Some((Category::Param, 0, "fields")),
        Kind::Enum => Some((Category::Variant, 0, "variants")),
        Kind::Params => Some((Category::Param, 0, "parameters")),
        Kind::StructLit => Some((Category::FieldInit, 0, "fields")),
        _ => None,
    }
}

fn insert(items: &mut Vec<Node>, op: &PatchOp, find: ItemFinder<'_>) -> Result<Change, String> {
    let snip = snippet(op)?;
    if op.at.is_empty() || op.at == "/" {
        let node = parse_snippet(Category::Item, snip)
            .map_err(|e| format!("E0905 snippet does not parse: {}", e.msg))?;
        let at = op.index.unwrap_or(items.len());
        if at > items.len() {
            return Err(format!(
                "E0908 index {at} is past the end ({} items)",
                items.len()
            ));
        }
        // It goes to the file of the item before it, and so to its module.
        let neighbor = items.get(at.saturating_sub(1));
        let module = neighbor.map_or("", |n| module_of(&n.val)).to_string();
        let mut node = in_module(node, &module);
        settle(&mut node);
        items.insert(at, node);
        return Ok(Change::Added(at));
    }
    let idx = locate_with(items, &op.at, find)?;
    let target = node_at(items, &idx);
    let Some((what, first, plural)) = list_of(target.kind) else {
        return Err(
            "E0906 insert target must be a block, a `match`, a struct, a struct literal, an enum or `params` (or \"\" to add an item)"
                .to_string(),
        );
    };
    check_hash(target, op)?;
    let node = parse_snippet(what, snip)
        .map_err(|e| format!("E0905 snippet does not parse: {}", e.msg))?;
    let end = match target.kind {
        Kind::Struct | Kind::Enum => members(target).len(),
        _ => target.kids.len(),
    };
    let at = op.index.unwrap_or(end);
    if at < first || at > end {
        return Err(format!(
            "E0908 index {at} is not between {first} and {end}, the places among the {plural}"
        ));
    }
    node_at_mut(items, &idx).kids.insert(at, node);
    settle(&mut items[idx[0]]);
    Ok(Change::Item(idx[0]))
}

fn delete(items: &mut Vec<Node>, op: &PatchOp, find: ItemFinder<'_>) -> Result<Change, String> {
    let idx = locate_with(items, &op.at, find)?;
    let target = node_at(items, &idx);
    check_hash(target, op)?;
    if idx.len() == 1 {
        items.remove(idx[0]);
        return Ok(Change::Removed(idx[0]));
    }
    let parent_idx = &idx[..idx.len() - 1];
    let child = idx[idx.len() - 1];
    let parent = node_at(items, parent_idx);
    let is_listed = list_of(parent.kind).is_some_and(|(what, first, _)| {
        child >= first && category(target.kind).is_some_and(|c| c == what)
    });
    if !is_listed {
        return Err(
            "E0907 only items, statements, arms, fields, variants and parameters can be deleted"
                .to_string(),
        );
    }
    node_at_mut(items, parent_idx).kids.remove(child);
    settle(&mut items[idx[0]]);
    Ok(Change::Item(idx[0]))
}
