//! Structured patches: `replace`, `insert`, `delete` addressed by node path.
//! Every edit of an existing node must carry `expect_hash`, the hash the agent
//! read, so a patch made against stale code is rejected instead of misapplied. With
//! `expect_item`, the hash of the whole item, a path cannot have come to mean another
//! node that looks the same either.

use crate::ast::{
    category, locate_with, members, node_at, node_at_mut, patterns, Category, ItemFinder, Kind,
    Node, Span,
};
use crate::defs::{last_part, module_of};
use crate::hash::to_hex;
use crate::json::{self, escape, Json};
use crate::parser::{in_module, parse_snippet_beside, settle_beside, Beside};
use crate::types::is_tuple;

#[derive(Clone, Debug, PartialEq)]
pub struct PatchOp {
    pub op: String,
    pub at: String,
    pub expect_hash: Option<String>,
    /// The hash the item around the node had before the patch.
    pub expect_item: Option<String>,
    pub index: Option<usize>,
    pub with: Option<String>,
}

impl PatchOp {
    pub fn replace(at: String, hash: u64, with: String) -> PatchOp {
        PatchOp {
            op: "replace".to_string(),
            at,
            expect_hash: Some(to_hex(hash)),
            expect_item: None,
            index: None,
            with: Some(with),
        }
    }

    pub fn to_json(&self) -> String {
        let mut s = format!("{{\"op\":{},\"at\":{}", escape(&self.op), escape(&self.at));
        if let Some(h) = &self.expect_hash {
            s.push_str(&format!(",\"expect_hash\":{}", escape(h)));
        }
        if let Some(h) = &self.expect_item {
            s.push_str(&format!(",\"expect_item\":{}", escape(h)));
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
        const KEYS: [&str; 6] = ["op", "at", "expect_hash", "expect_item", "index", "with"];
        if let Json::Obj(members) = j {
            if let Some((key, _)) = members.iter().find(|(k, _)| !KEYS.contains(&k.as_str())) {
                return Err(format!(
                    "a patch op has no `{key}`; it has `{}`",
                    KEYS.join("`, `")
                ));
            }
        }
        let text = |key: &str| match j.get(key) {
            None | Some(Json::Null) => Ok(None),
            Some(Json::Str(s)) => Ok(Some(s.clone())),
            Some(_) => Err(format!("`{key}` of a patch op is a string")),
        };
        let needed =
            |key: &str| text(key)?.ok_or_else(|| format!("a patch op needs a string `{key}`"));
        let index = match j.get("index") {
            None | Some(Json::Null) => None,
            Some(n) => Some(
                n.as_usize()
                    .ok_or("`index` of a patch op is a number from 0")?,
            ),
        };
        Ok(PatchOp {
            op: needed("op")?,
            at: needed("at")?,
            expect_hash: text("expect_hash")?,
            expect_item: text("expect_item")?,
            index,
            with: text("with")?,
        })
    }

    /// Whether it adds an item and not a part of one.
    pub(crate) fn adds_item(&self) -> bool {
        self.op == "insert" && (matches!(self.at.as_str(), "" | "/") || self.at.ends_with("::"))
    }

    /// Checks that `item`, the one around the node as it was before the patch, is the
    /// one the op was made for.
    pub(crate) fn fits_item(&self, item: &Node) -> Result<(), String> {
        let have = to_hex(item.hash());
        match &self.expect_item {
            Some(want) if *want != have => Err(format!(
                "E0902 stale patch: `{}` changed since this was made for it: its hash is {have}, not {want}; {READ_AGAIN}",
                item.val
            )),
            _ => Ok(()),
        }
    }
}

/// What to do about a patch that was made for something else.
const READ_AGAIN: &str =
    "check or read the tree again, and send several fixes of one check in one patch";

/// Accepts a bare array of ops, one op object, `{"patch":[...]}`, one diagnostic
/// (`{"fix":{"patch":[...]}}`), or the whole `graft check` report (the first
/// diagnostic that has a fix is used), so output can be piped back as is.
pub fn parse_patch(src: &str) -> Result<Vec<PatchOp>, String> {
    ops_from_json(&json::parse(src.trim_start_matches('\u{feff}'))?)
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
    // A file read by itself does not know its module, a path into it may.
    let find = |items: &[Node], name: &str| {
        let named = |name: &str| items.iter().position(|n| n.val == name);
        named(name).or_else(|| named(last_part(name)))
    };
    let mut cur = items.to_vec();
    let beside = Beside::of(items);
    for (i, op) in ops.iter().enumerate() {
        let item = find(items, op.at.split('/').next().unwrap_or(""));
        item.map_or(Ok(()), |i| op.fits_item(&items[i]))
            .and_then(|()| apply_in_place(&mut cur, op, &beside, &find))
            .map_err(|e| format!("op {i} ({} at `{}`): {e}", op.op, op.at))?;
    }
    Ok(cur)
}

/// Applies one op to `items` directly. `beside` says how the text in it is read. The op is validated before anything is
/// touched, so an `Err` leaves `items` as it was.
pub fn apply_in_place(
    items: &mut Vec<Node>,
    op: &PatchOp,
    beside: &Beside,
    find: ItemFinder<'_>,
) -> Result<Change, String> {
    match op.op.as_str() {
        "replace" => replace(items, op, beside, find),
        "insert" => insert(items, op, beside, find),
        "delete" => delete(items, op, beside, find),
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
        Err(format!("E0902 stale patch: expect_hash is {want} but the node hash is {have}; {READ_AGAIN}, or let `graft fix` do it"))
    }
}

fn snippet(op: &PatchOp) -> Result<&str, String> {
    op.with
        .as_deref()
        .ok_or_else(|| "E0903 `with` is required".to_string())
}

/// Gives every part of a node the place in the file that the one before it had.
fn take_place(n: &mut Node, span: Span) {
    n.span = span;
    for k in &mut n.kids {
        take_place(k, span);
    }
}

fn replace(
    items: &mut [Node],
    op: &PatchOp,
    beside: &Beside,
    find: ItemFinder<'_>,
) -> Result<Change, String> {
    let idx = locate_with(items, &op.at, find)?;
    let target = node_at(items, &idx);
    check_hash(target, op)?;
    let parent = (idx.len() >= 2).then(|| node_at(items, &idx[..idx.len() - 1]));
    let last = idx[idx.len() - 1];
    let is_pattern = parent.is_some_and(|p| p.kind == Kind::Arm && last < patterns(p).len());
    let cat = match category(target.kind) {
        _ if is_pattern => Category::Pattern,
        Some(c) => c,
        None => {
            return Err(format!(
                "E0904 `{}` nodes cannot be replaced directly; replace their parent",
                target.kind.name()
            ))
        }
    };
    // An `if` or a `match` is a value unless it stands in a block.
    let is_value = cat == Category::Stmt && parent.is_some_and(|p| p.kind != Kind::Block);
    let is_else = is_value && parent.is_some_and(|p| p.kind == Kind::If && last == 2);
    let cat = if is_value && !is_else {
        Category::Expr
    } else {
        cat
    };
    let mut new = parse_snippet_beside(cat, snippet(op)?, beside)
        .map_err(|e| format!("E0905 snippet does not parse: {}", e.msg))?;
    if is_else && !matches!(new.kind, Kind::Block | Kind::If) {
        return Err("E0909 the `else` part must be a block or an `if`".to_string());
    }
    if cat == Category::Item {
        new = in_module(new, module_of(&target.val));
    }
    if cat == Category::Effects {
        // A `static` stays one.
        new.val.clone_from(&target.val);
    }
    // What is said about something stays, unless there is something new to say.
    if new.comments.is_empty() {
        new.comments.clone_from(&target.comments);
    }
    take_place(&mut new, target.span);
    *node_at_mut(items, &idx) = new;
    settle_beside(&mut items[idx[0]], beside);
    Ok(Change::Item(idx[0]))
}

/// What a node has a list of, for the nodes that something can be added to or taken
/// from, and how many children come before it.
fn list_of(n: &Node) -> Option<(Category, usize, &'static str)> {
    match n.kind {
        // A tuple of another length is another type; it is replaced as a whole.
        Kind::StructLit if is_tuple(&n.val) => None,
        Kind::Block => Some((Category::Stmt, 0, "statements")),
        Kind::Match => Some((Category::Arm, 1, "arms")),
        Kind::Struct => Some((Category::Param, 0, "fields")),
        Kind::Enum => Some((Category::Variant, 0, "variants")),
        Kind::Params => Some((Category::Param, 0, "parameters")),
        Kind::StructLit => Some((Category::FieldInit, 0, "fields")),
        _ => None,
    }
}

/// Adds the item of `op` at `at`, as part of `module`.
pub(crate) fn insert_item(
    items: &mut Vec<Node>,
    op: &PatchOp,
    at: usize,
    module: &str,
    beside: &Beside,
) -> Result<Change, String> {
    let node = parse_snippet_beside(Category::Item, snippet(op)?, beside)
        .map_err(|e| format!("E0905 snippet does not parse: {}", e.msg))?;
    if at > items.len() {
        return Err(format!(
            "E0908 index {at} is past the end ({} items)",
            items.len()
        ));
    }
    let mut node = in_module(node, module);
    settle_beside(&mut node, beside);
    items.insert(at, node);
    Ok(Change::Added(at))
}

fn insert(
    items: &mut Vec<Node>,
    op: &PatchOp,
    beside: &Beside,
    find: ItemFinder<'_>,
) -> Result<Change, String> {
    if op.adds_item() {
        let at = op.index.unwrap_or(items.len());
        // It goes to the file of the item before it, and so to its module.
        let neighbor = items.get(at.saturating_sub(1));
        let module = neighbor.map_or("", |n| module_of(&n.val)).to_string();
        return insert_item(items, op, at, &module, beside);
    }
    let snip = snippet(op)?;
    let idx = locate_with(items, &op.at, find)?;
    let target = node_at(items, &idx);
    let Some((what, first, plural)) = list_of(target) else {
        return Err(
            "E0906 insert target must be a block, a `match`, a struct, a struct literal, an enum or `params` (or \"\" to add an item)"
                .to_string(),
        );
    };
    check_hash(target, op)?;
    let mut node = parse_snippet_beside(what, snip, beside)
        .map_err(|e| format!("E0905 snippet does not parse: {}", e.msg))?;
    // Parameters stand on the line of the function.
    let above = match target.kind {
        Kind::Params => std::mem::take(&mut node.comments),
        _ => Vec::new(),
    };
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
    items[idx[0]].comments.extend(above);
    settle_beside(&mut items[idx[0]], beside);
    Ok(Change::Item(idx[0]))
}

fn delete(
    items: &mut Vec<Node>,
    op: &PatchOp,
    beside: &Beside,
    find: ItemFinder<'_>,
) -> Result<Change, String> {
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
    let is_listed = list_of(parent).is_some_and(|(what, first, _)| {
        child >= first && category(target.kind).is_some_and(|c| c == what)
    });
    if !is_listed {
        return Err(
            "E0907 only items, statements, arms, fields, variants and parameters can be deleted"
                .to_string(),
        );
    }
    node_at_mut(items, parent_idx).kids.remove(child);
    settle_beside(&mut items[idx[0]], beside);
    Ok(Change::Item(idx[0]))
}
