//! Changes to the text: the layout of `graft fmt`, the fixes the compiler attaches to its
//! errors, and renaming. What is not certain to do what it says is refused.

use std::collections::{BTreeMap, HashSet};

use crate::ast::{locate_with, node_at, Kind, Node};
use crate::diag::{Diagnostic, Fix};
use crate::json::escape;
use crate::lexer::is_name;
use crate::parser::{parse_one_of, Beside};
use crate::patch::{self, Change, PatchOp};
use crate::printer;

use super::index::{Index, Key, Short};
use super::text::floor;
use super::workspace::Proj;

/// The one edit that turns `old` into `new`: what differs between what they start and end
/// with.
fn difference(proj: &Proj, file: usize, new: &str) -> Option<String> {
    let old = proj.text(file);
    if old == new {
        return None;
    }
    let (start, end, with) = changed_part(old, new);
    let lines = proj.lines(file);
    Some(format!(
        "{{\"range\":{},\"newText\":{}}}",
        lines.range(old, start, end),
        escape(with)
    ))
}
/// The edits that give the files of `changed` the texts they have there.
fn workspace_edit(proj: &Proj, changed: &BTreeMap<usize, String>) -> String {
    let files: Vec<String> = changed
        .iter()
        .filter_map(|(&file, text)| {
            let edit = difference(proj, file, text)?;
            Some(format!("{}:[{edit}]", escape(proj.uri(file))))
        })
        .collect();
    format!("{{\"changes\":{{{}}}}}", files.join(","))
}

pub fn formatting(proj: &Proj, file: usize) -> String {
    let Some(unit) = proj.units.get(file) else {
        return "null".to_string();
    };
    // What does not parse has no canonical form, and nothing of it may be lost.
    if !unit.errors.is_empty() {
        return "[]".to_string();
    }
    let module = proj.code.files.get(file).map_or("", |f| &f.module);
    let text = printer::print_items(proj.items_of(file).iter(), &unit.end_comments, module);
    format!("[{}]", difference(proj, file, &text).unwrap_or_default())
}

/// Whether `text` reads as exactly these items.
fn reads_as(proj: &Proj, file: usize, text: &str, items: &[&Node], end: &[String]) -> bool {
    let module = proj.code.files.get(file).map_or("", |f| &f.module);
    let Ok(parsed) = parse_one_of(text, file as u32, module, &proj.beside) else {
        return false;
    };
    let wanted = printer::print_items(items.iter().copied(), end, module);
    printer::print_items(parsed.items.iter(), &parsed.end_comments, module) == wanted
}

/// `with`, its later lines indented like the line that `at` is in.
fn indented(text: &str, at: usize, with: &str) -> String {
    let line = text.get(..at).unwrap_or_default();
    let line = line.rsplit('\n').next().unwrap_or_default();
    let indent: String = line
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect();
    with.replace('\n', &format!("\n{indent}"))
}

fn spliced(text: &str, from: usize, to: usize, with: &str) -> Option<String> {
    if from > to {
        return None;
    }
    Some(format!("{}{with}{}", text.get(..from)?, text.get(to..)?))
}

fn without_comments(item: &Node) -> Node {
    let mut copy = item.clone();
    copy.comments.clear();
    copy
}

/// The file with one op applied, changing as little of its text as will do: the node, or
/// else the item around it, or else all of the file in canonical form.
fn apply(proj: &Proj, op: &PatchOp) -> Option<(usize, String)> {
    let find = |items: &[Node], name: &str| {
        let named = |name: &str| items.iter().position(|n| n.val == name);
        named(name).or_else(|| named(crate::defs::last_part(name)))
    };
    // The items of the one file it is about; a new item without a neighbor goes to the
    // last.
    let head = op.at.split('/').next().unwrap_or_default();
    let found = find(&proj.code.items, head);
    let file = match found {
        Some(i) => proj.code.items.get(i)?.span.file as usize,
        None => proj.units.len().checked_sub(1)?,
    };
    let old = proj.items_of(file);
    if let Some(i) = find(old, head) {
        op.fits_item(&old[i]).ok()?;
    }
    let mut items = old.to_vec();
    let beside = Beside::of(old);
    let change = patch::apply_in_place(&mut items, op, &beside, &find).ok()?;
    let changed = match change {
        Change::Item(i) | Change::Removed(i) | Change::Added(i) => i,
    };
    let text = proj.text(file);
    let end = &proj.units.get(file)?.end_comments;
    let of_file: Vec<&Node> = items.iter().collect();
    let fits = |new: &Option<String>| {
        new.as_ref()
            .is_some_and(|t| reads_as(proj, file, t, &of_file, end))
    };
    let new = match change {
        Change::Item(_) => {
            let narrow = narrow(text, old, op, &find);
            if fits(&narrow) {
                narrow
            } else {
                let span = old.get(changed)?.span;
                let printed = printer::print_snippet(&without_comments(items.get(changed)?));
                spliced(text, span.start as usize, span.end as usize, &printed)
            }
        }
        Change::Added(_) => {
            let printed = printer::print_snippet(items.get(changed)?);
            Some(format!("{}\n\n{printed}\n", text.trim_end()))
        }
        Change::Removed(_) => {
            let span = old.get(changed)?.span;
            spliced(text, span.start as usize, span.end as usize, "")
        }
    };
    match fits(&new) {
        true => Some((file, new?)),
        false => {
            let module = proj.code.files.get(file).map_or("", |f| &f.module);
            let text = printer::print_items(of_file.into_iter(), end, module);
            Some((file, text))
        }
    }
}

/// The text with only the node of a `replace` written anew.
fn narrow(
    text: &str,
    items: &[Node],
    op: &PatchOp,
    find: crate::ast::ItemFinder<'_>,
) -> Option<String> {
    let with = op.with.as_deref().filter(|_| op.op == "replace")?;
    let at = locate_with(items, &op.at, find).ok()?;
    let node = node_at(items, &at);
    // A function that declares no effect has no place for them in the text.
    if node.kind == Kind::Effects && node.kids.is_empty() {
        let body = items.get(at[0])?.kids.get(3)?.span.start as usize;
        return spliced(text, body, body, &format!("{with} "));
    }
    let (from, to) = (node.span.start as usize, node.span.end as usize);
    let with = indented(text, from, with);
    // The `;` of a statement is not part of it.
    let with = match text.get(to..).is_some_and(|t| t.starts_with(';')) {
        true => with.strip_suffix(';').unwrap_or(&with),
        false => &with,
    };
    spliced(text, from, to, with)
}

/// The fix of a diagnostic applied to the files it touches.
fn applied(proj: &Proj, fix: &Fix) -> Option<BTreeMap<usize, String>> {
    let mut changed = BTreeMap::new();
    if let [op] = fix.patch.as_slice() {
        let (file, text) = apply(proj, op)?;
        changed.insert(file, text);
        return Some(changed);
    }
    let mut now = proj.copy(&BTreeMap::new());
    for op in &fix.patch {
        let (file, text) = apply(&now, op)?;
        now.set_text(file, &text);
        now.analyze();
        changed.insert(file, text);
    }
    Some(changed)
}

/// What differs between two texts: the part of the first, and what stands there instead.
fn changed_part<'a>(old: &str, new: &'a str) -> (usize, usize, &'a str) {
    let same = old.bytes().zip(new.bytes()).take_while(|(a, b)| a == b);
    let start = floor(new, floor(old, same.count()));
    let rest = old.as_bytes()[start..].iter().rev();
    let same = rest.zip(new.as_bytes()[start..].iter().rev());
    let mut tail = same.take_while(|(a, b)| a == b).count();
    while !old.is_char_boundary(old.len() - tail) || !new.is_char_boundary(new.len() - tail) {
        tail -= 1;
    }
    let with = new.get(start..new.len() - tail).unwrap_or_default();
    (start, old.len() - tail, with)
}

/// Applies what the compiler is sure of until none is left. The fixes that do not touch
/// each other go in together, and the whole is checked again for the next ones.
fn fix_all(proj: &Proj) -> BTreeMap<usize, String> {
    /// One fix can lead to the next without an end.
    const MOST_ROUNDS: usize = 30;
    let mut now = proj.copy(&BTreeMap::new());
    let mut changed = BTreeMap::new();
    let mut tried = HashSet::new();
    for _ in 0..MOST_ROUNDS {
        // Per file the parts to replace, none meeting another.
        let mut parts: BTreeMap<usize, Vec<(usize, usize, String)>> = BTreeMap::new();
        for d in &now.diagnostics {
            let Some(fix) = d.fix.as_ref().filter(|f| f.sure) else {
                continue;
            };
            let key: String = fix.patch.iter().map(PatchOp::to_json).collect();
            if tried.contains(&key) {
                continue;
            }
            let Some(files) = applied(&now, fix) else {
                tried.insert(key);
                continue;
            };
            let found: Vec<(usize, (usize, usize, String))> = files
                .iter()
                .map(|(&file, text)| {
                    let (from, to, with) = changed_part(now.text(file), text);
                    (file, (from, to, with.to_string()))
                })
                .collect();
            let meets = found.iter().any(|(file, (from, to, _))| {
                let taken = parts.get(file).map(Vec::as_slice).unwrap_or_default();
                taken.iter().any(|(f, t, _)| from <= t && f <= to)
            });
            if !meets {
                tried.insert(key);
                for (file, part) in found {
                    parts.entry(file).or_default().push(part);
                }
            }
        }
        if parts.is_empty() {
            break;
        }
        for (file, mut found) in parts {
            found.sort();
            let mut text = now.text(file).to_string();
            for (from, to, with) in found.iter().rev() {
                text = spliced(&text, *from, *to, with).unwrap_or(text);
            }
            now.set_text(file, &text);
            changed.insert(file, text);
        }
        now.analyze();
    }
    changed
}
fn action(title: &str, kind: &str, preferred: bool, edit: &str) -> String {
    format!(
        "{{\"title\":{},\"kind\":{},\"isPreferred\":{preferred},\"edit\":{edit}}}",
        escape(title),
        escape(kind)
    )
}

/// The quick fixes for the errors between two offsets, and "fix all".
pub fn code_actions(proj: &Proj, file: usize, from: usize, to: usize, only: &[String]) -> String {
    const MOST: usize = 20;
    let wants = |kind: &str| {
        only.is_empty()
            || only
                .iter()
                .any(|o| kind == o || kind.starts_with(&format!("{o}.")))
    };
    let (text, lines) = (proj.text(file), proj.lines(file));
    let path = proj.code.files.get(file).map_or("", |f| &f.path);
    let is_here = |d: &&Diagnostic| {
        let start = lines.offset_of(text, d.start);
        let end = lines.offset_of(text, d.end);
        d.file == path && start <= to && from <= end.max(start)
    };
    let mut out = Vec::new();
    let is_sure = |d: &Diagnostic| d.fix.as_ref().is_some_and(|f| f.sure);
    if wants("quickfix") {
        let here = proj.diagnostics.iter().filter(is_here);
        for fix in here.filter_map(|d| d.fix.as_ref()).take(MOST) {
            let Some(changed) = applied(proj, fix) else {
                continue;
            };
            let title = match fix.sure {
                true => fix.description.clone(),
                false => format!("maybe: {}", fix.description),
            };
            let edit = workspace_edit(proj, &changed);
            out.push(action(&title, "quickfix", fix.sure, &edit));
        }
    }
    let sure = proj.diagnostics.iter().filter(|d| is_sure(d)).count();
    let asked = only.iter().any(|o| o.starts_with("source"));
    let offered = !out.is_empty() && wants("quickfix") && sure > 1;
    if sure > 0 && (offered || asked && wants("source.fixAll.graft")) {
        let kind = if asked {
            "source.fixAll.graft"
        } else {
            "quickfix"
        };
        let edit = workspace_edit(proj, &fix_all(proj));
        out.push(action(
            "Fix all that the compiler is sure of",
            kind,
            false,
            &edit,
        ));
    }
    format!("[{}]", out.join(","))
}

/// The name at an offset, if it is one the program can change.
fn renamable(index: &Index, file: usize, offset: usize) -> Result<(Key, u32, u32), String> {
    let found = index
        .at(file, offset)
        .ok_or("there is no name here that can be changed")?;
    match &found.key {
        // One that stands in a file is declared there.
        Key::Module(_) if !index.of_key(&found.key).any(|o| o.is_declaration) => {
            Err("a module is named by its file or folder".to_string())
        }
        Key::Builtin(name) => Err(format!("`{name}` is part of the language")),
        Key::Item(name) if name == "main" => Err("the program starts with `main`".to_string()),
        key if index.local(key).is_some_and(|l| l.name == "self") => {
            Err("`self` is a word of the language".to_string())
        }
        key => match index.of_key(key).any(|o| o.is_declaration) {
            true => Ok((key.clone(), found.start, found.end)),
            false => Err("this is declared in the library".to_string()),
        },
    }
}

pub fn prepare_rename(proj: &Proj, file: usize, offset: usize) -> Result<String, String> {
    let (_, start, end) = renamable(proj.index(), file, offset)?;
    let lines = proj.lines(file);
    Ok(lines.range(proj.text(file), start as usize, end as usize))
}

/// For every occurrence, the first one of the same name: what refers to what.
fn shape(index: &Index) -> Vec<(u32, usize, bool)> {
    let mut first = std::collections::HashMap::new();
    let occurrences = index.occurrences.iter().enumerate();
    occurrences
        .map(|(i, o)| (o.file, *first.entry(&o.key).or_insert(i), o.is_declaration))
        .collect()
}

fn codes(proj: &Proj) -> Vec<&str> {
    let mut all: Vec<&str> = proj.diagnostics.iter().map(|d| d.code.as_str()).collect();
    all.sort_unstable();
    all
}

pub fn rename(proj: &Proj, file: usize, offset: usize, new: &str) -> Result<String, String> {
    if proj.has_syntax_errors() {
        return Err("fix the syntax errors first: what does not parse cannot be searched".into());
    }
    let index = proj.index();
    let (key, start, end) = renamable(index, file, offset)?;
    if !is_name(new) {
        return Err(format!("`{new}` cannot be a name"));
    }
    let old = proj.text(file).get(start as usize..end as usize);
    if old == Some(new) {
        return Ok("{\"changes\":{}}".to_string());
    }
    let mut places: BTreeMap<usize, Vec<(u32, u32, String)>> = BTreeMap::new();
    // `use shapes::area as size;`: where it is called `size`, it stays that.
    let own = match &key {
        Key::Item(full) | Key::Module(full) => full.rsplit("::").next(),
        _ => None,
    };
    if let (Some(own), Some(old)) = (own, old.filter(|old| own.is_some_and(|own| own != *old))) {
        return Err(format!(
            "`{old}` is another name for `{own}` here; change the `use` that gives it"
        ));
    }
    for o in index.of_key(&key) {
        let text = proj.text(o.file as usize);
        let was = text
            .get(o.start as usize..o.end as usize)
            .unwrap_or_default();
        if own.is_some_and(|own| own != was) {
            continue;
        }
        let with = match o.short {
            Short::No => new.to_string(),
            Short::Field => format!("{new}: {was}"),
            Short::Variable => format!("{was}: {new}"),
        };
        places
            .entry(o.file as usize)
            .or_default()
            .push((o.start, o.end, with));
    }
    let sources = places.keys().filter_map(|f| proj.code.files.get(*f));
    if let Some(of) = sources.into_iter().find(|f| f.is_of_package()) {
        return Err(format!(
            "`{}` is part of a package, which is changed where it is written",
            of.shown
        ));
    }
    let mut changed = BTreeMap::new();
    let mut edits = Vec::new();
    for (file, mut found) in places {
        found.sort();
        found.dedup();
        let (mut text, lines) = (proj.text(file).to_string(), proj.lines(file));
        let mut of_file = Vec::new();
        for (start, end, with) in found.iter().rev() {
            let (start, end) = (*start as usize, *end as usize);
            of_file.push(format!(
                "{{\"range\":{},\"newText\":{}}}",
                lines.range(proj.text(file), start, end),
                escape(with)
            ));
            text = spliced(&text, start, end, with).ok_or("the places overlap")?;
        }
        changed.insert(file, text);
        edits.push(format!(
            "{}:[{}]",
            escape(proj.uri(file)),
            of_file.join(",")
        ));
    }
    let after = proj.copy(&changed);
    let is_same = !after.has_syntax_errors()
        && codes(&after) == codes(proj)
        && shape(after.index()) == shape(index);
    if !is_same {
        return Err(format!(
            "`{new}` cannot be the new name: the program would not mean the same, for example because something else is called so"
        ));
    }
    Ok(format!("{{\"changes\":{{{}}}}}", edits.join(",")))
}
