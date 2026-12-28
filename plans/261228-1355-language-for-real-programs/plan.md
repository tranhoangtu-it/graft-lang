# Graft: a language real programs can be written in

Status: done. Next in the order of the user: speed, editors, binaries. Order fixed by the user: the language first, then speed, editors, binaries.

## Goal

Three programs, written only in Graft, run correctly on Windows and Linux:

1. **Word count**: reads a file named on the command line, prints the most frequent words, reports a missing file as an error message instead of a crash.
2. **JSON parser**: parses a real document into a recursive value, prints it back, reports the position of a syntax error.
3. **A tool made of several modules**, with its own tests run by `graft test`.

## One design for all of it

The features asked for (enum, generics, containers of anything, errors) share three foundations. They are built first, without changing what the language accepts, so the present test suite proves them.

- **Typed tree.** The checker writes the type of every expression, and its line, into the node. Ownership, the optimizer and lowering read it instead of guessing again.
- **Words.** Every value is a fixed number of 64-bit words. `i64`, `f64`, `bool`, `text`, `string`, `vec`, `map`, `box` are one word; a struct is its fields one after the other; an enum is a tag and room for its largest variant. A `vec<T>` stores elements `width(T)` words apart. Nothing needs a special case for "a vec of structs".
- **A small IR** (`ir.rs`) between the tree and x86-64: word locals, frame blocks, loads and stores, calls, structured control flow. Names are resolved to numbers before code generation. It is also what an optimizing back end will start from later.

Code that depends on a type (`drop`, `clone`, instances of generic functions) is generated per concrete type on demand, named by the type, and cached like any other function, so an edit still rebuilds only what it touches.

### Language decisions

| Topic | Decision |
|---|---|
| Borrows | `&T` and `&mut T` for any type, only as parameters, loop variables and match bindings, so they cannot dangle and need no lifetimes |
| Growing a container | `push(&mut v, x)`; replaces `v = vec_push(v, x)`, with an error and a fix for the old names |
| Enums | `enum Shape { Circle(f64), Empty }`, built as `Shape::Circle(1.0)`, taken apart by an exhaustive `match` statement |
| Errors | `option<T>` and `result<T, E>` are ordinary enums; `?` returns early |
| Generics | `fn first<T>(v: &[T]) -> ...`, `struct Pair<A, B>`; instantiated per type; checked once at the definition |
| Loops | `for i in a..b`, `for x in &v`, `break`, `continue` |
| Operators | `& \| ^ << >> >>>`, `+=` and friends (sugar the printer writes out), `==` and `<` on text and strings |
| Constants | `const NAME: T = value;`, evaluated by the compiler |
| Runtime errors | `error: index 7 is out of range for length 3` and `at main.gft:12 in main` on stderr, exit code 101 as before |
| Tests | functions named `test_*`, run by `graft test`, with `assert` |
| Assignment order | the value first, then the place it goes to |

## Phases

Details of the design: [design.md](design.md).

| # | Content | Done when | Status |
|---|---|---|---|
| 1 | Typed tree, words, IR; code generator on the IR | whole suite passes unchanged on both systems, build time not worse than 10 % | done |
| 2 | Runtime errors with reason and place; `for`, `break`, `continue`, bit operators, `+=`, `const`, text comparison, char and hex literals, `f64` | each in the interpreter and the random generator | done |
| 3 | `vec<T>`, owned values in structs, `&T`/`&mut T`, `push`/`pop`..., drop and clone per type | | done |
| 4 | `enum`, `match`, `option`, `result`, `?`, `for x in v`, recursive types | | done |
| 5 | Conversions, text functions, stdin, files, arguments, stderr, exit code, buffered output | word count works | done |
| 6 | Generic functions and types, function values, `map<K, V>`, sorting | JSON parser works | done |
| 7 | Modules, `graft test`, standard library | module tool works | done |
| 8 | Docs, README, IDE and `serve` checks, measurement of agents writing Graft | | done |

## Rules for every feature

- The reference interpreter and the random program generator learn it before it counts as done.
- New errors get an unused code, and a `fix` when the correction is certain.
- An incremental build equals a full build byte for byte.
- Windows and Linux both run the new tests.
- `docs/language.md` states it in one place; "Not in the language yet" shrinks.

## Risks

- **Aliasing.** `&mut` to any value makes it possible to grow a vec while one of its elements is borrowed. Rule: one call may not borrow or move the same variable twice when one use is `&mut`; loop variables and match bindings freeze what they come from.
- **Breaking names.** `vec`, `vec_push`, `string_push`, `string_append` change. The language is a day old in public; the compiler answers the old names with a fix.
- **Rollback.** One commit per phase on `worktree-text-arrays-oracle`; public `main` stays at `e756616` until the user says otherwise.

## Measurement with agents

Four agents (Claude Sonnet, 28 December 2026) that had never seen Graft got `docs/language.md`, the compiler and three tasks each. A wrapper logged every call of the compiler.

| Agent | Tasks | First compile | Mistakes |
|---|---|---|---|
| 1 | calculator, shortest path, inventory (4 modules) | 2 of 3 clean | `for x in list` took the list, which was used again |
| 2 | diff, CSV query, Game of Life (4 modules) | 2 of 3 clean | the same |
| 3 | script interpreter, editor with undo, bank (7 modules) | 2 of 3 clean | a type in parentheses |
| 4 | extending `samples/csv-report`, scheduler, word index | 2 of 3 clean | a loop over a field while another field changes |

About 3,300 lines in all. What followed from it: loops and `match` arms only look at a value that is used again; loops hold a field, not the whole struct; `x.f()` finds `f` beside the type of `x`; parentheses around a type; `is_letter`, `is_digit`, `is_space`, `codes`, `pad_start`, `pad_end`, and `to_upper`/`to_lower` for all scripts; what library functions take and give is on the page.

Looking into these cases turned up three older faults that the random programs had never reached: a list taken by a loop whose body assigned its variable, a value moved in an earlier round before a `break`, and a struct with a `map` in a local variable. The generator now makes such programs. Nine faults put into the new code on purpose were all noticed.

Not measured: other models, other languages, longer projects.
