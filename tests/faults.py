"""Breaks the compiler on purpose and sees whether the tests notice.

    python tests/faults.py            # every fault, some ten minutes
    python tests/faults.py 48 51      # only these
    python tests/faults.py hot        # those of one area, with the test program of that name
    python tests/faults.py --list     # what they are

A copy of the project in `target/faults` gets all faults at once, each behind a switch, so it
is built only once: a test program behaves as usual unless GRAFT_FAULT is the number of a
fault. Every fault changes what some program does; what only costs time is not in the list.
For each fault the test programs run, the quick ones first, until one fails. Those that
no test notices are listed at the end. A few can be noticed on one system only: the ones in
`pe.rs` and `windows.gft` on Windows, those in `linux.gft` and of partial writes on Linux.
"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
COPY = ROOT / "target" / "faults" / "project"
JOBS = 4
TIME_LIMIT = 300
# These take longest, so they come last, with fewer cases than usual.
SLOW = ["unicode", "ownership", "differential", "session_names", "serve", "linux"]
CASES = {"GRAFT_FUZZ_CASES": "200", "GRAFT_SERVE_CASES": "100", "GRAFT_OWNERSHIP_CASES": "60"}

# (area, file, what goes wrong, the code, the code with the fault). FAULT stands for the
# switch. A file of the library is changed as a whole when it is read, so it needs none.
FAULTS: list[tuple[str, str, str, str, str]] = [
    ("parser", "parser/exprs.rs", "| binds tighter than ^",
     "        \"|\" => 5,\n        \"^\" => 6,",
     "        \"|\" if FAULT => 6,\n        \"^\" if FAULT => 5,\n        \"|\" => 5,\n        \"^\" => 6,"),
    ("parser", "lexer.rs", "\\r means \\n",
     "                    'r' => out.push('\\r'),",
     "                    'r' => out.push(if FAULT { '\\n' } else { '\\r' }),"),
    ("parser", "parser/exprs.rs", "<< binds like *",
     "        \"<<\" | \">>\" => 8,",
     "        \"<<\" | \">>\" => if FAULT { 10 } else { 8 },"),
    ("parser", "parser/statics.rs", "a constant that calls a function is worked out by the compiler",
     "        if is_nothing || !needs_a_call(&item.kids[1]) {",
     "        if FAULT || is_nothing || !needs_a_call(&item.kids[1]) {"),
    ("printer", "printer.rs", "`Name {}` without parentheses",
     "let unclear = n.kind == Kind::StructLit && n.kids.is_empty();",
     "let unclear = n.kind == Kind::StructLit && n.kids.is_empty() && !FAULT;"),
    ("printer", "printer.rs", "control characters are written raw, which does not parse",
     "            c if (c as u32) < 0x20 || c == '\\u{7f}' => {",
     "            c if ((c as u32) < 0x20 || c == '\\u{7f}') && !FAULT => {"),
    ("printer", "printer.rs", "& &x is written &&x",
     "let nested = u8::from(n.kids[0].kind == Kind::Ref);",
     "let nested = u8::from(n.kids[0].kind == Kind::Ref && !FAULT);"),
    ("printer", "printer.rs", "lines of the inner operators of a long expression are not noted",
     "        for inner in &rest[1..] {\n            self.starts(inner);\n        }",
     "        for inner in &rest[1..] {\n            if !FAULT {\n                self.starts(inner);\n            }\n        }"),
    ("printer", "printer.rs", "`S { x: x }` is written `S { x }`",
     "        if several && value.kind",
     "        if (several || FAULT) && value.kind"),
    ("printer", "printer.rs", "fmt loses comments at the end of a struct or enum",
     "            self.text(\",\");\n            self.newline();\n        }\n        self.comments(&n.end_comments, 1);\n",
     "            self.text(\",\");\n            self.newline();\n        }\n        if !FAULT {\n            self.comments(&n.end_comments, 1);\n        }\n"),
    ("printer", "printer.rs", "fmt loses comments above an arm",
     "            self.comments(&arm.comments, level + 1);",
     "            if !FAULT {\n                self.comments(&arm.comments, level + 1);\n            }"),
    ("printer", "printer.rs", "fmt loses comments at the end of a block",
     "        self.comments(&b.end_comments, level + 1);",
     "        if !FAULT {\n            self.comments(&b.end_comments, level + 1);\n        }"),
    ("checker", "check/places.rs", "v[f(&mut v)]: index may change what it indexes",
     "if cx.was_changed(mark..cx.mark(), var, path) {",
     "if !FAULT && cx.was_changed(mark..cx.mark(), var, path) {"),
    ("checker", "check/places.rs", "a + f(&mut a): right operand may change the left one",
     "if cx.was_changed(o.mark..cx.mark(), o.var, &o.path) {",
     "if !FAULT && cx.was_changed(o.mark..cx.mark(), o.var, &o.path) {"),
    ("checker", "check/calls.rs", "f(&s, take(s)): borrow for a call while another argument takes it",
     "if cx.was_changed(marks[l.arg + 1]..end, l.var, &l.path) {",
     "if !FAULT && cx.was_changed(marks[l.arg + 1]..end, l.var, &l.path) {"),
    ("checker", "check/stmts.rs", "after a `break`, what earlier rounds moved away counts as there",
     "            b.moved.extend(later);",
     "            if !FAULT {\n                b.moved.extend(later);\n            }"),
    ("checker", "check/matches.rs", "empty range pattern accepted",
     "(Some(from), Some(to)) if from <= to => {}",
     "(Some(from), Some(to)) if from <= to || FAULT => {}"),
    ("checker", "check/context.rs", "renewed on one branch counts as renewed on both (use after move in a loop)",
     "        both.renewed.retain(|r| other.renewed.contains(r));",
     "        if !FAULT {\n            both.renewed.retain(|r| other.renewed.contains(r));\n        }"),
    ("checker", "check/places.rs", "x = .. while a loop or match looks into x",
     "        self.may_write(var, path, \"changed\", s, cx);\n",
     "        if !FAULT {\n            self.may_write(var, path, \"changed\", s, cx);\n        }\n"),
    ("checker", "check/places.rs", "x[i] = .. while a loop or match looks into x",
     "            self.may_write(var, &spot.path, \"changed\", s, cx);\n",
     "            if !FAULT {\n                self.may_write(var, &spot.path, \"changed\", s, cx);\n            }\n"),
    ("checker", "check/variants.rs", "a function with effects may be a function value",
     "} else if !sig.effects.is_empty() {",
     "} else if !sig.effects.is_empty() && !FAULT {"),
    ("checker", "check/calls.rs", "push(&mut v, x) while a loop looks into v",
     "                self.may_write(var, &spot.path, \"changed\", a, cx);",
     "                if !FAULT {\n                    self.may_write(var, &spot.path, \"changed\", a, cx);\n                }"),
    ("checker", "check/stmts.rs", "code after an endless loop counts as reachable (correct programs refused)",
     "cond.kind == Kind::Bool && cond.val == \"true\";",
     "cond.kind == Kind::Bool && cond.val == \"true\" && !FAULT;"),
    ("checker", "check/cases.rs", "a match over bool need not cover both",
     "        if ty == Ty::Bool {\n            return Some(vec![",
     "        if ty == Ty::Bool && FAULT {\n            return Some(vec![(Case::Bool(true), vec![])]);\n        }\n        if ty == Ty::Bool {\n            return Some(vec!["),
    ("checker", "check/places.rs", "v[0].name can be moved out of its list",
     "        if spot.movable != Movable::Yes {\n            let why",
     "        if FAULT && spot.movable == Movable::Element && n.kind == Kind::Field {\n            return;\n        }\n        if spot.movable != Movable::Yes {\n            let why"),
    ("checker", "check/stmts.rs", "an inner loop may take a list an outer one looks into",
     "                .is_none_or(|(v, path)| cx.holder(v, path).is_none());",
     "                .is_none_or(|(v, path)| cx.holder(v, path).is_none() || FAULT);"),
    ("checker", "check/matches.rs", "a match may take a value a loop around looks into",
     "s.movable == Movable::Yes && s.var.is_none_or(|v| cx.holder(v, &s.path).is_none())",
     "s.movable == Movable::Yes\n                    && s.var\n                        .is_none_or(|v| cx.holder(v, &s.path).is_none() || FAULT)"),
    ("checker", "check/conversions.rs", "`?` may return an error of another type",
     "        if cx.unify(wanted, error) {\n            return None;\n        }\n        let hint = match to {",
     "        if cx.unify(wanted, error) || FAULT {\n            return None;\n        }\n        let hint = match to {"),
    ("checker", "check/exprs.rs", "functions can be compared",
     "            if matches!(ty, Ty::Fn(..)) {\n                let msg = \"functions cannot",
     "            if matches!(ty, Ty::Fn(..)) && !FAULT {\n                let msg = \"functions cannot"),
    ("checker", "check/calls.rs", "two different fields lent in one call are refused",
     "(o.mutable || l.mutable) && overlap(&o.path, &l.path));",
     "(o.mutable || l.mutable) && (FAULT || overlap(&o.path, &l.path)));"),
    ("checker", "check/context.rs", "field `a` counts as overlapping field `ab` (correct programs refused)",
     "rest.is_empty() || rest.starts_with('.')",
     "rest.is_empty() || rest.starts_with('.') || FAULT"),
    ("checker", "check/calls.rs", "x.f() with an effect needs no `uses io`",
     "        for effect in &sig.effects {\n            self.need_effect",
     "        for effect in sig.effects.iter().filter(|_| !(FAULT && n.val.starts_with('.'))) {\n            self.need_effect"),
    ("checker", "check/context.rs", "a list can be changed while a loop goes through it",
     "            return true;\n        };\n        let start = self.path[..h.depth]",
     "            return !FAULT;\n        };\n        let start = self.path[..h.depth]"),
    ("checker", "check/context.rs", "a place can be changed while a variable borrows it",
     "        is_used_later(start, h.since, &self.path[h.depth..], names.clone())",
     "        !FAULT && is_used_later(start, h.since, &self.path[h.depth..], names.clone())"),
    ("checker", "check/calls.rs", "what comes after a function that never returns counts as reached",
     "        cx.stop();\n        cx.fresh_never()\n    }\n\n    /// Whether a function of the library",
     "        if !FAULT {\n            cx.stop();\n        }\n        cx.fresh_never()\n    }\n\n    /// Whether a function of the library"),
    ("lowering", "lower/exprs.rs", "a value taken out of a heap cell is still owned there",
     "            self.write(place.part(word, 1), vec![Expr::Const(0)])?;",
     "            if !FAULT {\n                self.write(place.part(word, 1), vec![Expr::Const(0)])?;\n            }"),
    ("lowering", "lower/exprs.rs", "(a + b) + f()? leaks the left string when `?` returns",
     "            if can_leave(right) {",
     "            if can_leave(right) && !FAULT {"),
    ("lowering", "lower/exprs.rs", "S { a: string, b: f()? } leaks a when `?` returns",
     "            let leaves = fields[i + 1..].iter().any(|(_, n)| can_leave(n));",
     "            let leaves = fields[i + 1..].iter().any(|(_, n)| can_leave(n)) && !FAULT;"),
    ("lowering", "lower/exprs.rs", "[a, f()?] leaks when `?` returns",
     "        let leaves = n.kids.iter().any(can_leave);",
     "        let leaves = n.kids.iter().any(can_leave) && !FAULT;"),
    ("lowering", "lower/calls.rs", "g(a + b, f()?) leaks when `?` returns",
     "            let leaves = n.kids[i + 1..].iter().any(can_leave);",
     "            let leaves = n.kids[i + 1..].iter().any(can_leave) && !FAULT;"),
    ("lowering", "lower/calls.rs", "return f(&own) frees `own` before the jump",
     "            || (borrows && self.frees(0))",
     "            || (borrows && self.frees(0) && !FAULT)"),
    ("lowering", "lower/control.rs", "for i in 0..n: a change of n in the body changes the end",
     "            Expr::Get(l) if !is_written(&body, l) => to,",
     "            Expr::Get(l) if !is_written(&body, l) || FAULT => to,"),
    ("lowering", "lower/flow.rs", "a variable that is empty before a loop and set in it is not zeroed",
     "            if nodes.iter().any(|n| assigns(n, name)) {",
     "            if nodes.iter().any(|n| assigns(n, name)) && !FAULT {"),
    ("lowering", "lower/matches.rs", "what a pattern leaves out with `_` is leaked",
     "        if p.kind != Kind::Pattern || p.kids.is_empty() {\n            return self.drop_value(place, ty);",
     "        if p.kind != Kind::Pattern || p.kids.is_empty() {\n            if FAULT { return Ok(()); }\n            return self.drop_value(place, ty);"),
    ("lowering", "lower/matches.rs", "the cell of a recursive variant is leaked by a match",
     "            self.out.push(Stmt::Do(free));",
     "            if !FAULT {\n                self.out.push(Stmt::Do(free));\n            }"),
    ("lowering", "lower/exprs.rs", "[S { .. }; n] fills an array of structs wrongly",
     "                    step: 8 * stride as i32,",
     "                    step: if FAULT { 8 } else { 8 * stride as i32 },"),
    ("lowering", "lower/glue.rs", "a < b of lists reads past the end of the shorter b",
     "                s.refuse(Expr::bin(Bin::Eq, Expr::Get(other), end), 1);",
     "                if !FAULT {\n                    s.refuse(Expr::bin(Bin::Eq, Expr::Get(other), end), 1);\n                }"),
    ("lowering", "lower/control.rs", "what the condition of a while takes is freed again",
     "            l.after(&mut cond, Lowerer::end_round)",
     "            if FAULT {\n                return Ok(());\n            }\n            l.after(&mut cond, Lowerer::end_round)"),
    ("lowering", "lower/show.rs", "print(\"a {}\", f()) writes `a ` before f runs",
     "        if words.len() > 1 || count > 1 && matches!(template[0], Piece::Text(_)) {",
     "        if words.len() > 1 || count > 1 && matches!(template[0], Piece::Text(_)) && !FAULT {"),
    ("lowering", "lower/matches.rs", "a..=b in a pattern leaves out b",
     "Expr::bin(Bin::Le, key.clone(), Expr::Const(end(1)));",
     "Expr::bin(if FAULT { Bin::Lt } else { Bin::Le }, key.clone(), Expr::Const(end(1)));"),
    ("lowering", "lower/control.rs", "a..=b in a loop leaves out b",
     "Expr::Const(to + 1))",
     "Expr::Const(to + i64::from(!FAULT)))"),
    ("lowering", "lower/control.rs", "a..=b in a loop goes one too far when b is a variable",
     "let goes_on = Expr::bin(Bin::Lt, Expr::Get(i), to);",
     "let goes_on = Expr::bin(if FAULT { Bin::Le } else { Bin::Lt }, Expr::Get(i), to);"),
    ("lowering", "lower/glue.rs", "drop runs for what was moved away",
     "            let is_alive = place.word(alive);",
     "            let is_alive = if FAULT { Expr::Const(1) } else { place.word(alive) };"),
    ("lowering", "layout.rs", "a value with a drop goes on living where it was moved from",
     "        owners.extend(alive);",
     "        owners.extend(alive.filter(|_| !FAULT));"),
    ("lowering", "lower/exprs.rs", "a static of another type is the one from before",
     "            true => makeup(vec![ty], self.types),",
     "            true if !FAULT => makeup(vec![ty], self.types),\n            true => String::new(),"),
    ("optimiser", "optimize.rs", "functions that are only used as values are dropped",
     "    if let Some(Ty::Named(name, _)) = n.target.get() {",
     "    if let (Some(Ty::Named(name, _)), true) = (n.target.get(), n.kind == Kind::Call || !FAULT) {"),
    ("optimiser", "optimize/fold.rs", "shifts of constants are worked out modulo 32",
     "    let by = (b & 63) as u32;",
     "    let by = (b & if FAULT { 31 } else { 63 }) as u32;"),
    ("optimiser", "optimize/fold.rs", "x & 1 is x",
     "            (Bin::And, 1) if self.is_flag(a) => return Is(a),",
     "            (Bin::And, 1) if FAULT || self.is_flag(a) => return Is(a),"),
    ("optimiser", "optimize/memory.rs", "a store changes nothing that is known by another address",
     "            (None, None) => true,",
     "            (None, None) => !FAULT,"),
    ("optimiser", "optimize/memory.rs", "a call leaves what it was lent as it was",
     "                .is_some_and(|at| !b.blocks[at].has_escaped)",
     "                .is_some_and(|at| FAULT || !b.blocks[at].has_escaped)"),
    ("optimiser", "optimize/loops.rs", "the length of a list that grows in a loop is read once",
     "        Op::Len => return stores.all == Writes::Anything,",
     "        Op::Len => return stores.all == Writes::Anything && !FAULT,"),
    ("optimiser", "optimize/loops.rs", "a loop looks at its memory once although it stores there",
     "    stores.all != Writes::Nothing\n        || stores",
     "    !FAULT && stores.all != Writes::Nothing\n        || !FAULT && stores"),
    ("optimiser", "optimize/loops.rs", "a check comes before what a round does before it",
     "                                && is_quiet\n",
     "                                && (is_quiet || FAULT)\n"),
    ("optimiser", "optimize/range.rs", "a quotient of a negative number is less than it can be",
     "x.1 < 0 { x.1 / y.1 }",
     "x.1 < 0 && !FAULT { x.1 / y.1 }"),
    ("optimiser", "optimize/range.rs", "v[i] is not checked for i <= v.len()",
     "                Bin::Le => (a, b, 1),",
     "                Bin::Le => (a, b, if FAULT { 0 } else { 1 }),"),
    ("optimiser", "optimize/simplify.rs", "what one way worked out counts on the other one as well",
     "above.is_above(g.insts[*first as usize].block, *b);",
     "FAULT || above.is_above(g.insts[*first as usize].block, *b);"),
    ("optimiser", "optimize/choose.rs", "a choice takes the other value",
     "g.inst(Op::Select, [cond, x, y], b);",
     "g.inst(Op::Select, if FAULT { [cond, y, x] } else { [cond, x, y] }, b);"),
    ("optimiser", "optimize/graph.rs", "the word of a static is read once",
     "Symbol::Table(name) => !name.starts_with(STATIC_SLOT),",
     "Symbol::Table(name) => FAULT || !name.starts_with(STATIC_SLOT),"),
    ("codegen", "codegen.rs", "large frames are taken without touching every page",
     "fn take_stack(a: &mut Asm, bytes: usize) {\n",
     "fn take_stack(a: &mut Asm, bytes: usize) {\n    if FAULT {\n        a.sub_rsp(bytes as i32);\n        return;\n    }\n"),
    ("codegen", "codegen.rs", "NaN <= x is true",
     "            Bin::FLe => (true, Cc::Ae),",
     "            Bin::FLe if FAULT => (false, Cc::Be),\n            Bin::FLe => (true, Cc::Ae),"),
    ("codegen", "codegen.rs", "NaN == x is true",
     "            self.a.float_equal_to_rax();",
     "            if FAULT {\n                self.a.setcc_to_rax(Cc::E);\n            } else {\n                self.a.float_equal_to_rax();\n            }"),
    ("codegen", "asm.rs", "argument words from the 17th on are stored in the wrong place",
     "            Ok(d8) => self.raw(&[0x44 | ((reg & 7) << 3), 0x24, d8 as u8]),",
     "            Ok(d8) => self.raw(&[0x44 | ((reg & 7) << 3), 0x24, d8 as u8]),\n            Err(_) if FAULT => self.raw(&[0x44 | ((reg & 7) << 3), 0x24, disp as u8]),"),
    ("codegen", "asm.rs", "call of a function value held in r12..r15",
     "        let n = r as u8;\n        if n >= 8 {\n            self.raw(&[0x41]);\n        }\n        self.raw(&[0xFF, 0xD0 | (n & 7)]);",
     "        let n = r as u8;\n        if n >= 8 && !FAULT {\n            self.raw(&[0x41]);\n        }\n        self.raw(&[0xFF, 0xD0 | (n & 7)]);"),
    ("codegen", "codegen.rs", "p.x + change(&mut p) reads p.x after the call",
     "                    return (!past.has_call()).then(|| Opd::Mem(d + first + offset));",
     "                    return (!past.has_call() || FAULT).then(|| Opd::Mem(d + first + offset));"),
    ("codegen", "codegen/tail.rs", "tail call: calls in arguments run from right to left",
     "        (backward && calm).then(",
     "        (backward && (calm || FAULT)).then("),
    ("codegen", "codegen/memory.rs", "v[3] of a list of 3 is not caught (constant index)",
     "                self.a.cmp_mem_imm(object, v);\n                Cc::Be",
     "                self.a.cmp_mem_imm(object, v);\n                if FAULT {\n                    Cc::B\n                } else {\n                    Cc::Be\n                }"),
    ("codegen", "codegen/memory.rs", "v[i] with i == len(v) is not caught",
     "                self.a.cmp_mem(r, object);\n                Cc::Ae",
     "                self.a.cmp_mem(r, object);\n                if FAULT {\n                    Cc::A\n                } else {\n                    Cc::Ae\n                }"),
    ("linker", "pe.rs", "Windows: read-only data is writable",
     "        rdata_fo,\n        0x4000_0040,",
     "        rdata_fo,\n        if FAULT { 0xC000_0040 } else { 0x4000_0040 },"),
    ("linker", "pe.rs", "Windows: code is writable",
     "        0x6000_0020,",
     "        if FAULT { 0xE000_0020 } else { 0x6000_0020 },"),
    ("linker", "pe.rs", "Windows: the NX flag is missing",
     "if hot { 0x8100 } else { 0x8160 }",
     "if hot { 0x8100 } else if FAULT { 0x8060 } else { 0x8160 }"),
    ("linker", "link.rs", "runtime errors name the first file for all files",
     "        let slot = file.min(files.len());",
     "        let slot = if FAULT { 0 } else { file.min(files.len()) };"),
    ("linker", "link.rs", "a reused buffer keeps the old image",
     "    out.clear();\n    out.reserve",
     "    if !FAULT {\n        out.clear();\n    }\n    out.reserve"),
    ("linker", "elf.rs", "Linux: read-only data is writable",
     "let rights = if has_addresses {",
     "let rights = if has_addresses || FAULT {"),
    ("library", "prelude/heap.gft", "large blocks are never given back to the system",
     "    if bytes > 67108864 || kept > 33554432 {",
     "    if bytes < 0 {"),
    ("library", "prelude/map.gft", "a map with 8, 16, .. entries is full: looking for a missing key never ends",
     "    if count * 4 >= len(slots) * 3 {",
     "    if count >= len(slots) {"),
    ("library", "prelude/map.gft", "remove leaves a hole before an entry that then is not found",
     ">= (at - free & mask) {",
     "> (at - free & mask) {"),
    ("library", "prelude/map.gft", "after a remove the entry that moved is not found",
     "    if i != last {\n        let moved",
     "    if i > last {\n        let moved"),
    ("library", "prelude/vec.gft", "insert in the middle writes past the block",
     "    __copy_up(at, at + step, (len - i) * step);",
     "    __copy_up(at, at + step, len * step);"),
    ("library", "prelude/vec.gft", "remove in the middle reads and writes past the block",
     "    __copy(at + step, at, (len - 1 - i) * step);",
     "    __copy(at + step, at, (len - 1) * step);"),
    ("library", "prelude/vec.gft", "v.slice(3, 1) is not refused",
     "    let len = len(v);\n    if to < 0 || to > len || from < 0 || from > to {\n        __slice_error(from, to, len, __line, __site);\n    }\n    let like",
     "    let len = len(v);\n    if to < 0 || to > len || from < 0 {\n        __slice_error(from, to, len, __line, __site);\n    }\n    let like"),
    ("library", "prelude/vec.gft", "sort_by of more than 8 elements does not keep equal ones in order",
     "let second = if natural { v[j] < v[i] } else { less(v[j], v[i]) };",
     "let second = if natural { v[j] < v[i] } else { !less(v[i], v[j]) };"),
    ("library", "prelude/vec.gft", "lists of more than 64 elements are not sorted",
     "    while run < n {\n        if in_place",
     "    while run < n && run < 64 {\n        if in_place"),
    ("library", "prelude/vec.gft", "truncate and clear leak the elements",
     "        if __owns(v) {\n            for i in kept..len {",
     "        if __owns(v) && len < 0 {\n            for i in kept..len {"),
    ("library", "prelude/number.gft", "shortest digits of powers of two",
     "    let uneven = if m == 1 << 52 && e > -1074 { 1 } else { 0 };",
     "    let uneven = 0;"),
    ("library", "prelude/number.gft", "parse_f64 rounds ties up instead of to even",
     "rest == half && (len(over) > 0 || bits & 1 != 0)",
     "rest == half"),
    ("library", "prelude/number.gft", "{:.n} rounds ties up instead of to even",
     "    if is_half && (is_more || odd) {",
     "    if is_half {"),
    ("library", "prelude/string.gft", "parse_i64 refuses the 16 largest numbers",
     "sum < -922337203685477580",
     "sum <= -922337203685477580"),
    ("library", "prelude/string.gft", "split at a separator of several bytes",
     "        push(&mut out, __part(s, from, to));\n        from = to + len(at);",
     "        push(&mut out, __part(s, from, to));\n        from = to + 1;"),
    ("library", "prelude/string.gft", "lines keeps the \\r of a Windows line",
     "if to > from && s[to - 1] == '\\r' {",
     "if to > from && s[to - 1] == 0 {"),
    ("library", "prelude/io.gft", "read_line cuts lines longer than 60,000 bytes",
     "        __poke(h + 328, __peek(h + 336));\n        if !__more_input() {\n            break;",
     "        __poke(h + 328, __peek(h + 336));\n        if __peek(line) > 60000 || !__more_input() {\n            break;"),
    ("library", "prelude/io.gft", "read_file stops after the first 4 KB",
     "        if __peek(all - 8) - len < 2000 {",
     "        if __peek(all - 8) - len < 0 {"),
    ("library", "prelude/windows.gft", "args: backslashes before a quote are doubled",
     "if at_quote { slashes / 2 } else { slashes }",
     "if at_quote { slashes } else { slashes }"),
    ("library", "prelude/windows.gft", "now_ms is centuries off (Windows)",
     "    __peek(answer) / 10000 - 11644473600000",
     "    __peek(answer) / 10000 - 11644473600"),
    ("library", "prelude/windows.gft", "clock_ns counts whole seconds only (Windows)",
     "    ticks / per_second * 1000000000 + ticks % per_second * 1000000000 / per_second",
     "    ticks / per_second * 1000000000"),
    ("library", "prelude/windows.gft", "arguments and file names with characters beyond U+FFFF are garbled (Windows)",
     "if code >> 10 == 54 && i < units &&",
     "if code >> 10 == 54 && i < 0 &&"),
    ("library", "prelude/core.gft", "clamp above the upper bound gives the lower one",
     "else if x > high { high }",
     "else if x > high { low }"),
    ("library", "prelude/string.gft", "index_of_from with a negative start reads before the string",
     "    let at = __find_part(s, part, if from < 0 { 0 } else { from });",
     "    let at = __find_part(s, part, from);"),
    ("library", "prelude/heap.gft", "0.0 and -0.0 are two keys of a map",
     "__mix(__seed(), if x == 0.0 { 0 } else { __word(x) })",
     "__mix(__seed(), __word(x))"),
    ("library", "prelude/output.gft", "exit loses what was printed",
     "fn __quit(code: i64) {\n    __flush(1);",
     "fn __quit(code: i64) {"),
    ("library", "prelude/linux.gft", "env(\"PAT\") finds PATH (Linux)",
     "__starts_with(entry, name) && __peek8(entry + n) == '='",
     "__starts_with(entry, name) && __peek8(entry + n) != 0"),
    ("library", "prelude/vec.gft", "swap(i, len) is not refused",
     "    if j < 0 || j >= len {",
     "    if j < 0 || j > len {"),
    ("library", "prelude/vec.gft", "remove(len) is not refused",
     "    if i < 0 || i >= len {\n        __index_error(i, len, __line, __site);\n    }\n    let step = __stride(v);\n    let list",
     "    if i < 0 || i > len {\n        __index_error(i, len, __line, __site);\n    }\n    let step = __stride(v);\n    let list"),
    ("library", "prelude/f64.gft", "round(0.5) is 0",
     "    if abs(x - t) >= 0.5 {",
     "    if abs(x - t) > 0.5 {"),
    ("library", "prelude/output.gft", "more than 64 KiB of small pieces run over the output buffer",
     "    if __peek(h + 264) + bytes > 65536 {",
     "    if __peek(h + 264) + bytes > 131072 {"),
    ("library", "prelude/string.gft", "push_char of a character beyond U+FFFF",
     "__push(s, 0xF0 | code >> 18);",
     "__push(s, 0xF0 | code >> 17);"),
    ("library", "prelude/map.gft", "maps are equal when their keys are",
     "        if a.values[i] != b.values[j] {",
     "        if a.values[i] != b.values[j] && i < 0 {"),
    ("library", "prelude/string.gft", "a part at the very end of a string is not found",
     "    for i in from..len(s) - n + 1 {",
     "    for i in from..len(s) - n {"),
    ("library", "prelude/linux.gft", "a partial write loses the rest (Linux)",
     "    while left > 0 {\n        let n = __write_some(stream, at, left);",
     "    if left > 0 {\n        let n = __write_some(stream, at, left);"),
    ("library", "prelude/io.gft", "a partial write to a file loses the rest and says ok",
     "        at += n;\n        left -= n;",
     "        at += n;\n        left = 0;"),
    ("library", "prelude/map.gft", "m.insert(k, v) forgets the value from before",
     "        return some(replace(&mut m.values[i], value));",
     "        m.values[i] = value;\n        return none;"),
    ("library", "prelude/vec.gft", "retain leaves the elements where they are",
     "        if wanted(v[i]) {\n            if kept != i {",
     "        if wanted(v[i]) {\n            if false {"),
    ("library", "prelude/arc.gft", "the last owner of an Arc frees nothing",
     "__fetch_add(at, -1) == 1 {\n        __end_shared(a);",
     "__fetch_add(at, -1) == 0 {\n        __end_shared(a);"),
    ("library", "prelude/mutex.gft", "a mutex that goes away while it is held is freed at once",
     "    if at != 0 && __fetch_add(at, 4) == 0 {",
     "    if at != 0 && __fetch_add(at, 4) >= 0 {"),
    ("library", "prelude/once_lock.gft", "set changes a value that is there",
     "    if !__begin_once(at) {\n        return err(value);\n    }",
     "    if !__begin_once(at) {\n        __poke(at, 1);\n    }"),
    ("library", "prelude/http.gft", "an answer says one byte too little",
     "        out += \"Content-Length: {len(answer.body)}\\r\\n\";",
     "        out += \"Content-Length: {len(answer.body) - 1}\\r\\n\";"),
    ("session", "session.rs", "after an edit of a generic function its old instances stay",
     "        self.generic |= is_generic(item);",
     "        self.generic |= is_generic(item) && !FAULT;"),
    ("session", "session/names.rs", "users of a function as a value are not checked again",
     "        if matches!(n.kind, Kind::Call | Kind::Var) {",
     "        if matches!(n.kind, Kind::Call | Kind::Var) && !(FAULT && n.kind == Kind::Var) {"),
    ("session", "session.rs", "callers keep their code when a signature changes",
     "            self.slots[i].code = None;",
     "            if !FAULT {\n                self.slots[i].code = None;\n            }"),
    ("session", "session.rs", "an error about an unknown function stays after it was added",
     "            todo.extend(self.bad.iter().copied());",
     "            if !FAULT {\n                todo.extend(self.bad.iter().copied());\n            }"),
    ("session", "session/names.rs", "callers inside the same module are not found",
     "    h.write_str(last_part(name.trim_start_matches('.')));",
     "    if FAULT {\n        h.write_str(name.trim_start_matches('.'));\n    } else {\n        h.write_str(last_part(name.trim_start_matches('.')));\n    }"),
    ("session", "session.rs", "suggestions of other errors are out of date",
     "            if slot.has_errors()\n                || touched",
     "            if (slot.has_errors() && !FAULT)\n                || touched"),
    ("session", "session.rs", "instances of generic functions keep calling a function whose signature changed",
     "        if touched.broad || touched.generic || touched.moved {",
     "        if touched.broad || touched.generic || (touched.moved && !FAULT) {"),
    ("patch", "patch.rs", "a stale replacement is accepted",
     "    let target = node_at(items, &idx);\n    check_hash(target, op)?;\n    let parent",
     "    let target = node_at(items, &idx);\n    if !FAULT {\n        check_hash(target, op)?;\n    }\n    let parent"),
    ("patch", "patch.rs", "a stale delete is accepted",
     "    check_hash(target, op)?;\n    if idx.len() == 1 {",
     "    if !FAULT {\n        check_hash(target, op)?;\n    }\n    if idx.len() == 1 {"),
    ("hot", "lower/doors.rs", "a loop takes over a variable that was moved away",
     "own if round.dead.contains(&own) => '-',",
     "own if !FAULT && round.dead.contains(&own) => '-',"),
    ("hot", "lower/doors.rs", "a loop takes over a variable that may have been moved away",
     "own if round.maybe.contains(&own) => '?',",
     "own if !FAULT && round.maybe.contains(&own) => '?',"),
    ("hot", "lower/doors.rs", "two names for one thing are taken for two things",
     "let known = self.words.iter().position(|w| w == l);",
     "let known = self.words.iter().position(|w| w == l && !FAULT);"),
    ("hot", "lower/doors.rs", "a loop takes over a variable that never got a value",
     "            if v.is_unset || v.lazy.is_some() {",
     "            if v.is_unset && !FAULT || v.lazy.is_some() {"),
    ("hot", "lower/doors.rs", "a loop goes on with values of another shape",
     "keys.key.push_str(&makeup(types, self.types));",
     "if !FAULT { keys.key.push_str(&makeup(types, self.types)); }"),
    ("hot", "build.rs", "functions go by their name alone",
     "    makeup(types, sigs)\n}",
     "    if FAULT { String::new() } else { makeup(types, sigs) }\n}"),
    ("hot", "lower/values.rs", "what is in the frame is not reached by its address",
     "if !is_steady(&base) || self.is_hot && matches!(base, Expr::Addr(..)) {",
     "if !is_steady(&base) || self.is_hot && !FAULT && matches!(base, Expr::Addr(..)) {"),
    ("hot", "lower/control.rs", "an inner loop forgets what the loop around it needs",
     "            l.hidden = Hidden {\n                kind: kind.to_string(),\n                words,",
     "            l.hidden = Hidden {\n                kind: kind.to_string(),\n                words: if FAULT { Vec::new() } else { words },"),
    ("hot", "codegen/doors.rs", "a loop hands over one variable too few",
     "for (i, l) in door_.words.iter().enumerate() {",
     "for (i, l) in door_.words.iter().enumerate().skip(usize::from(FAULT)) {"),
    ("hot", "hot.rs", "the tables of a new version leave out where loops go on",
     "if is_other || takes == Takes::Loops || addresses[*slot] == 0 {",
     "if !FAULT && (is_other || takes == Takes::Loops) || addresses[*slot] == 0 {"),
    ("hot", "hot.rs", "new functions keep the places of old ones",
     "        if takes == Takes::Changes {\n            for (slot, at) in version.slots",
     "        if takes == Takes::Changes && !FAULT {\n            for (slot, at) in version.slots"),
    ("hot", "codegen/plan.rs", "a loop that comes in looks for parameters where the caller of the old code put them",
     "let needs_slots = in_regs || !f.doors.is_empty();",
     "let needs_slots = in_regs || !f.doors.is_empty() && !FAULT;"),
]

SWITCH = """//! Faults for testing the tests. GRAFT_FAULT=<number> turns one on.
use std::sync::OnceLock;

pub(crate) fn on(number: usize) -> bool {
    static ACTIVE: OnceLock<usize> = OnceLock::new();
    let read = || std::env::var("GRAFT_FAULT").ok()?.parse().ok();
    *ACTIVE.get_or_init(|| read().unwrap_or(0)) == number
}

/// A file of the library, with the active fault if it is in there.
pub(crate) fn library(text: &'static str) -> &'static str {
    match LIBRARY.iter().find(|(n, old, _)| on(*n) && text.contains(old)) {
        Some((_, old, new)) => Box::leak(text.replace(old, new).into_boxed_str()),
        None => text,
    }
}

const LIBRARY: &[(usize, &str, &str)] = &[
%s
];
"""


def rust(text: str) -> str:
    """The text as a string literal, which looks the same in JSON."""
    return json.dumps(text, ensure_ascii=False)


def replace(path: Path, old: str, new: str) -> None:
    text = path.read_text(encoding="utf-8")
    if text.count(old) != 1:
        raise SystemExit(f"{path.name} has {text.count(old)} places like this, not one:\n{old}")
    path.write_text(text.replace(old, new), encoding="utf-8", newline="\n")


def copy_project() -> None:
    shutil.rmtree(COPY, ignore_errors=True)
    COPY.mkdir(parents=True)
    tracked = subprocess.run(["git", "ls-files", "-co", "--exclude-standard"], cwd=ROOT, capture_output=True,
                             text=True, check=True)
    for name in tracked.stdout.splitlines():
        if (ROOT / name).is_file():
            (COPY / name).parent.mkdir(parents=True, exist_ok=True)
            (COPY / name).write_bytes((ROOT / name).read_bytes().replace(b"\r\n", b"\n")
                                      if name.endswith((".rs", ".gft", ".md")) else (ROOT / name).read_bytes())


def place_faults() -> None:
    source = COPY / "src"
    library = []
    for number, (_, file, _, old, new) in enumerate(FAULTS, 1):
        if file.startswith("prelude/"):
            count = (source / file).read_text(encoding="utf-8").count(old)
            if count != 1:
                raise SystemExit(f"{file} has {count} places like this, not one:\n{old}")
            library.append(f"    ({number}, {rust(old)}, {rust(new)}),")
        else:
            replace(source / file, old, new.replace("FAULT", f"crate::fault::on({number})"))
    (source / "fault.rs").write_text(SWITCH % "\n".join(library), encoding="utf-8", newline="\n")
    lib = source / "lib.rs"
    lib.write_text(lib.read_text(encoding="utf-8") + "\npub(crate) mod fault;\n", encoding="utf-8", newline="\n")
    files = 'shared.chain(system.into_iter().map(|text| ("", text)))'
    replace(source / "prelude.rs", files, f"{files}.map(|(m, s)| (m, crate::fault::library(s)))")


def build() -> dict[str, str]:
    """The test programs by name."""
    command = ["cargo", "test", "--no-run", "--message-format=json"]
    done = subprocess.run(command, cwd=COPY, stdout=subprocess.PIPE, text=True, encoding="utf-8")
    if done.returncode != 0:
        raise SystemExit("the copy with the faults does not build")
    programs = {}
    for line in done.stdout.splitlines():
        message = json.loads(line)
        if message.get("executable") and message["profile"]["test"]:
            name = message["target"]["name"]
            kind = message["target"]["kind"][0]
            programs[f"{name} ({kind})" if kind != "test" else name] = message["executable"]
    return programs


def end_all(process: subprocess.Popen) -> None:
    """Ends a test program with the programs it started: a fault can make one of those run forever."""
    if os.name == "nt":
        subprocess.run(["taskkill", "/T", "/F", "/PID", str(process.pid)], capture_output=True)
    else:
        try:
            os.killpg(process.pid, 9)
        except ProcessLookupError:
            pass
    process.wait()


def fails(program: str, number: int) -> bool:
    env = {**os.environ, **CASES, "GRAFT_FAULT": str(number), "RUST_BACKTRACE": "0"}
    own_group = {"start_new_session": True} if os.name != "nt" else {}
    process = subprocess.Popen(
        [program], cwd=COPY, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, **own_group
    )
    try:
        failed = process.wait(TIME_LIMIT) != 0
    except subprocess.TimeoutExpired:
        # A test that never ends notices the fault too.
        end_all(process)
        return True
    if failed and os.name == "nt":
        # A test that gave up on a program it started may have left it running.
        left = f"Get-CimInstance Win32_Process -Filter 'ParentProcessId={process.pid}' | ForEach-Object {{ taskkill /T /F /PID $_.ProcessId }}"
        subprocess.run(["powershell", "-NoProfile", "-Command", left], capture_output=True)
    return failed


def main() -> None:
    area = next((a for a in sys.argv[1:] if a.isalpha()), None)
    every = [n for n in range(1, len(FAULTS) + 1) if area in (None, FAULTS[n - 1][0])]
    chosen = [int(a) for a in sys.argv[1:] if a.isdigit()] or every
    if "--list" in sys.argv:
        for number in chosen:
            area, file, what, _, _ = FAULTS[number - 1]
            print(f"{number:>4} {area:<10} {file:<22} {what}")
        return
    copy_project()
    place_faults()
    programs = build()
    if area in programs:
        programs = {area: programs[area]}
    names = sorted(programs, key=lambda name: (SLOW.index(name) + 1 if name in SLOW else 0, name))
    broken = [name for name in names if fails(programs[name], 0)]
    if broken:
        raise SystemExit(f"without any fault these fail already: {', '.join(broken)}")

    def first_to_notice(number: int) -> tuple[int, str | None, float]:
        start = time.time()
        by = next((name for name in names if fails(programs[name], number)), None)
        return number, by, time.time() - start

    unnoticed = []
    with ThreadPoolExecutor(JOBS) as pool:
        for number, by, seconds in pool.map(first_to_notice, chosen):
            print(f"{number:>4} {seconds:>5.0f} s  {by or 'NOT NOTICED'}: {FAULTS[number - 1][2]}", flush=True)
            if by is None:
                unnoticed.append(number)
    print(f"{len(chosen) - len(unnoticed)} of {len(chosen)} faults were noticed")
    for number in unnoticed:
        print(f"not noticed: {number} {FAULTS[number - 1][2]}")


if __name__ == "__main__":
    main()
