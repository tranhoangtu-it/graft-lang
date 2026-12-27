# Phase 1: structs (2b)

## Language
```
struct Pt { x: i64, y: i64 }
struct Seg { a: Pt, b: Pt, on: bool }

fn mid(s: Seg) -> Pt { return Pt { x: (s.a.x + s.b.x) / 2, y: (s.a.y + s.b.y) / 2 }; }
```
- Top-level item `struct Name { field: type, ... }`, >= 1 field. Field types: `i64`, `bool`, `text`, another struct.
  No recursion, no arrays/slices as fields, at most 64 flattened scalar fields.
- Literal `Name { f: e, ... }` lists every field in declaration order (order = evaluation order).
- `p.a.x` reads, `p.a.x = e;` writes (root must be `let mut`), `q = p;` copies. Value semantics.
- By-value parameters and results. A call that returns a struct must be the whole
  `let` initializer, assignment right side, `return` operand, or a statement.
- Out of scope: borrowed structs, struct arrays, struct equality, field access on call results.

## Representation
- `p.a.x` is one identifier token; `Var("p.a.x")`, `Assign("p.a.x")`. No new node for access.
- New nodes: `Struct` (item; kids `FieldDecl(name)[Type]`), `StructLit(name)[FieldInit(name)[expr]]`.
- `Type.val` may now be a struct name (`types::Ty::Struct`).

## Lowering (new `src/lower.rs`, runs after the checker, per function)
- struct local -> scalar locals named `p.a.x`; by-value param -> one param per leaf; call arg -> leaves.
- struct result -> hidden last param `.ret: &mut [i64]`; `return S{..}` -> `.ret[j] = leaf; return;`.
  Caller makes `let mut .tN = [0; k]`, calls with `&mut .tN`, then loads leaves.
- Whole-struct assignment from a literal goes through temps (the right side may read the target).
- Struct changes invalidate generated code of every function that mentions the struct name.

## Checker (new `src/check_struct.rs`)
E0501 duplicate field, E0502 bad field type, E0503 recursive struct, E0504 unknown struct,
E0505 too many fields, E0510 literal field missing/extra, E0511 literal field out of order,
E0512 unknown field, E0513 field access on a non-struct, E0514 struct-returning call in a
disallowed position, E0515 index/borrow of a dotted path. Fixes where mechanical (reorder, add `let mut`).

## Files
lexer (dotted ident, `struct`), ast, parser, printer, types, check, check_struct, lower, codegen entry,
session, patch, main, tests/common/{mod,interp,random_program}.rs, tests/structs.rs, e2e, roundtrip, ide.html (keyword).

## Steps
1. syntax + printer + round-trip generator; commit
2. checker + tests/structs.rs; commit
3. lowering + wiring in main/session/tests; commit
4. oracle + random programs + differential; e2e; commit
5. serve property run, IDE in Chrome, mutation checks, docs, memory note; commit

## Risks
- Session code cache must drop on struct change (else stale layout): covered by a serve test.
- Evaluation order across struct arguments: leaves evaluated left to right, tested by e2e with `print` side effects.
