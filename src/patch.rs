//! Structured patches: `replace`, `insert`, `delete` addressed by node path.
//! Every edit of an existing node must carry `expect_hash`, the hash the agent
//! read, so a patch made against stale code is rejected instead of misapplied.

use crate::ast::{category, locate_with, node_at, node_at_mut, Category, ItemFinder, Kind, Node};
use crate::hash::to_hex;
use crate::json::{self, escape, Json};
use crate::parser::parse_snippet;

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
    /// The contents of `items[i]` changed (a body edit, or the whole function replaced).
    Item(usize),
    /// A function was inserted at `items[i]`.
    Added(usize),
    /// The function that was at `items[i]` was removed.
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
        items
            .iter()
            .position(|n| n.kind == Kind::Fn && n.val == name)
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
        Err(format!("E0902 stale patch: expect_hash is {want} but the node hash is {have}; re-read the tree"))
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
    let new = parse_snippet(cat, snippet(op)?)
        .map_err(|e| format!("E0905 snippet does not parse: {}", e.msg))?;
    if idx.len() >= 2 {
        let parent = node_at(items, &idx[..idx.len() - 1]);
        let is_else_slot = parent.kind == Kind::If && idx[idx.len() - 1] == 2;
        if is_else_slot && !matches!(new.kind, Kind::Block | Kind::If) {
            return Err("E0909 the `else` part must be a block or an `if`".to_string());
        }
    }
    *node_at_mut(items, &idx) = new;
    Ok(Change::Item(idx[0]))
}

fn insert(items: &mut Vec<Node>, op: &PatchOp, find: ItemFinder<'_>) -> Result<Change, String> {
    let snip = snippet(op)?;
    if op.at.is_empty() || op.at == "/" {
        let node = parse_snippet(Category::Item, snip)
            .map_err(|e| format!("E0905 snippet does not parse: {}", e.msg))?;
        let at = op.index.unwrap_or(items.len());
        if at > items.len() {
            return Err(format!(
                "E0908 index {at} is past the end ({} functions)",
                items.len()
            ));
        }
        items.insert(at, node);
        return Ok(Change::Added(at));
    }
    let idx = locate_with(items, &op.at, find)?;
    let target = node_at(items, &idx);
    if target.kind != Kind::Block {
        return Err("E0906 insert target must be a block (or \"\" to add a function)".to_string());
    }
    check_hash(target, op)?;
    let stmt = parse_snippet(Category::Stmt, snip)
        .map_err(|e| format!("E0905 snippet does not parse: {}", e.msg))?;
    let at = op.index.unwrap_or(target.kids.len());
    if at > target.kids.len() {
        return Err(format!(
            "E0908 index {at} is past the end ({} statements)",
            target.kids.len()
        ));
    }
    node_at_mut(items, &idx).kids.insert(at, stmt);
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
    if node_at(items, parent_idx).kind != Kind::Block {
        return Err("E0907 only statements and whole functions can be deleted".to_string());
    }
    node_at_mut(items, parent_idx).kids.remove(child);
    Ok(Change::Item(idx[0]))
}
