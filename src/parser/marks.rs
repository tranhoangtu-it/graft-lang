//! The marks that names bear while a file with modules is read, `double__in1__`, and how a name is
//! written without its mark: as it is seen from the module the item is in. See `nested.rs`.

use crate::ast::{Kind, Node};
use crate::lexer::SyntaxError;
use crate::types::{intern, Ty};

use super::nested::{split, Meaning, Module, Modules, Seen, ALWAYS, OFTEN_OWN};

/// The beginning of a mark. A file with this in a name of its own gets the other one.
pub(super) const MARKS: [&str; 2] = ["__in", "__of"];

/// Ends a mark.
const END: &str = "__";

impl Modules {
    /// A name of the file with the mark of its module.
    fn marked(&self, module: usize, name: &str) -> String {
        let of = self.all[module].belongs_to;
        // The function a program starts with is looked for by its name.
        match of == 0 && name == "main" {
            true => name.to_string(),
            false => format!("{name}{}{of}{END}", self.mark),
        }
    }

    /// The path into another file as it is written here.
    fn written_outside(&self, path: &[String]) -> String {
        let declared = self.others.find(path);
        let path = declared.as_deref().unwrap_or(path);
        let first = path.first().map_or("", String::as_str);
        let is_known = |m: &Module| m.inside.contains_key(first) || m.declared.contains_key(first);
        let is_always = path.len() == 1 && !self.file.is_empty() && ALWAYS.contains(&first);
        // What the modules around the file have is seen first, and is not known here.
        let is_hidden = is_always || self.file.len() > 1 && self.file[0] != first;
        // What is at the root of the program is what a path from there means.
        let own = usize::from(self.file.is_empty());
        match self.all[own..].iter().any(is_known) || is_hidden {
            true => format!("crate::{}", path.join("::")),
            false => path.join("::"),
        }
    }

    /// How a path is written while the file is read; none if it stays as it is.
    pub(super) fn rewritten(&self, seen: Seen, path: &str) -> Option<String> {
        let (parts, after) = split(path);
        let name = parts.last()?;
        let text = match self.resolve(seen, &parts)? {
            Meaning::Module(_) => return None,
            Meaning::Item(m, own, rest) => {
                let mut text = self.marked(m, &own);
                for part in rest {
                    text = format!("{text}::{part}");
                }
                text
            }
            Meaning::Outside(path) => self.written_outside(&path),
            // The library is meant, although the program has this name too.
            Meaning::OfRust(path) => {
                let is_own = |m: &Module| m.declared.contains_key(name.as_str());
                let is_often = !self.file.is_empty() && OFTEN_OWN.contains(&name.as_str());
                // `PI` alone is nothing here, and has its place in the library.
                let is_constant = path.iter().any(|part| part == "consts");
                let can_be_own = is_often || is_constant || self.all.iter().any(is_own);
                if parts.len() > 1 || path.last() != Some(name) || !can_be_own {
                    return None;
                }
                path.join("::")
            }
        };
        Some(text + after)
    }

    /// The text of a literal with the names in its `{..}` as `rewritten` has them.
    pub(super) fn in_text(
        &self,
        text: &str,
        seen: Seen,
        is_other: &dyn Fn(&str) -> bool,
    ) -> Option<String> {
        let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let mut out = String::with_capacity(text.len());
        let mut changed = false;
        // Depth of braces, and whether the hole is past its `:` or inside of a string.
        let (mut depth, mut spec, mut quoted) = (0usize, false, false);
        let mut rest = text;
        while let Some(c) = rest.chars().next() {
            let starts = (c.is_ascii_alphabetic() || c == '_') && !out.ends_with(is_part);
            if depth > 0 && !quoted && starts {
                let mut end = 0;
                loop {
                    end += rest[end..].chars().take_while(|c| is_part(*c)).count();
                    let next = |n: usize| rest[end + n..].starts_with(|c: char| is_part(c));
                    match rest[end..].starts_with("::") && next(2) {
                        true => end += 2,
                        false if rest[end..].starts_with('.') && next(1) && !spec => end += 1,
                        false => break,
                    }
                }
                let (path, after) = rest.split_at(end);
                rest = after;
                let is_path = !out.ends_with('.') && !out.ends_with("::");
                let is_meant = !spec || after.starts_with('$');
                let is_called = after.starts_with('(');
                let own = path.split(['.', ':']).next().unwrap_or(path);
                let is_hidden = !path.contains("::") && !is_called && is_other(own);
                let seen = Seen { is_called, ..seen };
                match self
                    .rewritten(seen, path)
                    .filter(|_| is_path && is_meant && !is_hidden)
                {
                    Some(new) => {
                        changed = true;
                        out.push_str(&new);
                    }
                    None => out.push_str(path),
                }
                continue;
            }
            out.push(c);
            rest = &rest[c.len_utf8()..];
            match c {
                '"' if depth > 0 => quoted = !quoted,
                '{' | '}' if depth == 0 && rest.starts_with(c) => {
                    out.push(c);
                    rest = &rest[1..];
                }
                '{' if !quoted => depth += 1,
                '}' if !quoted => {
                    depth = depth.saturating_sub(1);
                    spec = false;
                }
                ':' if depth > 0 && !quoted => match rest.starts_with(':') {
                    true => {
                        out.push(':');
                        rest = &rest[1..];
                    }
                    false => spec = true,
                },
                _ => {}
            }
        }
        changed.then_some(out)
    }

    /// `text` with the names in it as they are written in `module`.
    fn unmarked(&self, text: &str, module: usize) -> String {
        let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some((at, ..)) = next_mark(rest, self.mark) {
            // The names of the language are of ASCII.
            let own = rest[..at]
                .bytes()
                .rev()
                .take_while(|b| is_part(char::from(*b)));
            let from = at - own.count();
            out.push_str(&rest[..from]);
            // A name can be made of others, each with its mark.
            let end = rest[from..]
                .find(|c| !is_part(c))
                .map_or(rest.len(), |i| from + i);
            let (whole, mut after) = (&rest[from..end], &rest[from..end]);
            let mut of = None;
            while let Some((_, end, k)) = next_mark(after, self.mark) {
                after = &after[end..];
                of = Some(k);
            }
            let name = plain(whole);
            match of.filter(|k| after.is_empty() && self.has(*k, &name)) {
                Some(k) => out.push_str(&self.seen_from(module, k, &name)),
                None => out.push_str(&name),
            }
            rest = &rest[end..];
        }
        out.push_str(rest);
        out
    }

    /// Whether something in `module` is called so.
    fn has(&self, module: usize, name: &str) -> bool {
        let mut parts = self.all.iter().filter(|m| m.belongs_to == module);
        parts.any(|m| m.declared.contains_key(name))
    }

    /// How the item `name` of the module `of` is written in `module`.
    fn seen_from(&self, module: usize, of: usize, name: &str) -> String {
        let here = &self.all[module].path;
        let there = &self.all[of].path;
        if module == of {
            return name.to_string();
        }
        let is_inside = there.starts_with(here);
        let mut path: Vec<&str> = match is_inside {
            true => Vec::new(),
            false => self.file.iter().map(String::as_str).collect(),
        };
        let skip = if is_inside { here.len() } else { 0 };
        path.extend(there[skip..].iter().map(String::as_str));
        path.push(name);
        let first = path[0];
        // What is called so in this module or one around it, or everywhere, is seen first.
        let around = std::iter::successors(Some(module), |m| self.all[*m].parent);
        let mut around = around.filter(|m| *m != 0 || !self.file.is_empty());
        let is_hidden = !is_inside
            && (around.any(|m| self.has(m, first) || self.all[m].inside.contains_key(first))
                || path.len() == 1 && ALWAYS.contains(&first));
        match is_hidden {
            true => format!("crate::{}", path.join("::")),
            false => path.join("::"),
        }
    }

    fn unmark_type(&self, ty: Ty, module: usize) -> Ty {
        ty.map(&mut |t| match t {
            Ty::Named(name, args) if name.contains(self.mark) => {
                let args: Vec<Ty> = args.iter().map(|a| self.unmark_type(*a, module)).collect();
                Some(Ty::Named(
                    intern(&self.unmarked(name, module)),
                    Ty::leak_all(&args),
                ))
            }
            Ty::Dyn(name, args) if name.contains(self.mark) => {
                let args: Vec<Ty> = args.iter().map(|a| self.unmark_type(*a, module)).collect();
                Some(Ty::Dyn(
                    intern(&self.unmarked(name, module)),
                    Ty::leak_all(&args),
                ))
            }
            _ => None,
        })
    }

    fn unmark(&self, n: &mut Node, module: usize) {
        if n.val.contains(self.mark) {
            n.val = match n.kind {
                // The name of a field, which was written like that of a function.
                Kind::FieldInit | Kind::Field | Kind::TypeParam => plain(&n.val),
                _ => self.unmarked(&n.val, module),
            };
        }
        if let Some(ty) = n.ty.get() {
            n.ty.set(self.unmark_type(ty, module));
        }
        for k in &mut n.kids {
            self.unmark(k, module);
        }
    }

    /// Takes the marks off an item that was read at `offset`, which gets its name in the file.
    pub(super) fn place(&self, mut item: Node, offset: u32) -> Node {
        let mut module = self.at(offset);
        // What belongs to a type of the file stands beside that type.
        let owner = item.val.rsplit_once("::").map(|(owner, _)| owner);
        if let Some(of) = owner.and_then(|o| self.module_of_mark(o)) {
            module = of;
        }
        self.unmark(&mut item, module);
        let path = &self.all[module].path;
        if !path.is_empty() {
            item.val = format!("{}::{}", path.join("::"), item.val);
        }
        item
    }

    /// The module that a name with a mark at its end is of.
    fn module_of_mark(&self, name: &str) -> Option<usize> {
        let (_, end, of) = next_mark(name, self.mark)?;
        (end == name.len() && !name.contains(['<', ':'])).then_some(of)
    }

    /// An error says the names as the program has them.
    pub(super) fn unmark_error(&self, e: &mut SyntaxError) {
        if e.msg.contains(self.mark) {
            e.msg = self.unmarked(&e.msg, self.at(e.start));
        }
    }
}

/// The next mark in `text`: where it starts and ends, and its number.
fn next_mark(text: &str, mark: &str) -> Option<(usize, usize, usize)> {
    let mut from = 0;
    while let Some(at) = text[from..].find(mark).map(|i| from + i) {
        let number = at + mark.len();
        let digits = text[number..]
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count();
        let end = number + digits;
        if digits > 0 && text[end..].starts_with(END) {
            let of = text[number..end].parse().ok()?;
            return Some((at, end + END.len(), of));
        }
        from = number;
    }
    None
}

/// The name without the marks in it.
pub(super) fn plain(name: &str) -> String {
    let mut out = name.to_string();
    for mark in MARKS {
        while let Some((from, to, _)) = next_mark(&out, mark) {
            out.replace_range(from..to, "");
        }
    }
    out
}
