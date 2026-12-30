//! `for line in file.lines()`: the lines are read as the loop asks for them, so that a
//! file of any size can be gone through, and a program that answers its input line by
//! line can. Elsewhere `lines` gives them all at once.

use super::flow::Var;
use super::values::Place;
use super::{add, Lowerer, R};
use crate::ast::{Kind, Node};
use crate::ir::{Bin, Callee, Expr, Stmt};
use crate::types::Ty;

/// The functions whose lines can be asked for one by one, each with the one that does.
const LINES: [(&str, &str); 4] = [
    ("std::File::lines", "std::File::next_line"),
    ("std::ChildStdout::lines", "std::ChildStdout::next_line"),
    ("std::ChildStderr::lines", "std::ChildStderr::next_line"),
    ("std::Stdin::lines", "std::Stdin::next_line"),
];

impl<'a> Lowerer<'a> {
    /// The function that gives the next line, if `items` is all lines of something.
    pub(super) fn line_source(&self, items: &Node) -> Option<&'static str> {
        if items.kind != Kind::Call {
            return None;
        }
        let (name, _) = self.target(items)?;
        let found = LINES.iter().find(|(all, _)| *all == name);
        found.map(|(_, one)| *one)
    }

    /// The loop over the lines of what `source` is.
    pub(super) fn for_lines(
        &mut self,
        s: &'a Node,
        source: &'a Node,
        next: &'static str,
        first: Option<&'a str>,
        second: &'a str,
    ) -> R<()> {
        let mark = self.vars.len();
        let noted = self.ty(s)?;
        let from = self.ty(source)?;
        let from = match from {
            Ty::Ref(t, _) => *t,
            other => other,
        };
        // In a block of its own, which the loop changes and which goes when it ends.
        let values = self.value_of(source, from)?;
        let block = self.local(values.len().max(1), false);
        let place = Place::at(Expr::Addr(block, 0));
        self.write(place.clone(), values)?;
        let owners = self.layouts.owners(from)?;
        self.vars.push(Var {
            owners,
            ..Var::plain("", from, place)
        });
        let i = match first {
            Some(name) if name != "_" => {
                let i = self.word_local();
                self.set(i, Expr::Const(0));
                Some((name, i))
            }
            _ => None,
        };
        let gives = Ty::with_args("option", &[noted]);
        let shape = self.layouts.shape(gives)?;
        let inside = shape.members[1].first().map_or((1, 0), |p| (p.at, p.width));
        self.enter_loop(&s.kids[1..], None)?;
        let body = self.aside(|l| {
            let mark = l.vars.len();
            let symbol = l.symbol_of(next, &[]);
            let words = vec![Expr::Addr(block, 0)];
            let found = l.result_of(Callee::Fn(symbol), words, gives)?;
            let found = l.boxed(found)?;
            let ended = Expr::bin(Bin::Eq, found.word(0), Expr::Const(0));
            l.out
                .push(Stmt::If(ended, vec![Stmt::Break(0)], Vec::new()));
            if let Some((name, i)) = i {
                let place = Place::Words(vec![Expr::Get(i)]);
                l.vars.push(Var::plain(name, Ty::I64, place));
            }
            let mut line = l.read(found.part(inside.0, inside.1), noted)?;
            l.hold_all(&mut line);
            l.declare_given(second, noted, line)?;
            l.block(&s.kids[1])?;
            l.leave(mark)?;
            if !l.flow.stopped {
                l.end_round()?;
            }
            Ok(())
        })?;
        let mut after = Vec::new();
        if let Some((_, i)) = i {
            after.push(Stmt::Set(i, add(Expr::Get(i), 1)));
        }
        self.out.push(Stmt::Loop {
            cond: Expr::Const(1),
            body,
            next: after,
        });
        self.leave_loop(true);
        self.leave(mark)
    }
}
