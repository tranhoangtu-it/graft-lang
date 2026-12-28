# Contributing

Issues and pull requests are welcome, in English or Vietnamese. For a change to the
language itself, open an issue first: the whole point is to keep it small.

## Set up

```console
$ cargo build --release
$ cargo test
```

The compiler has no dependencies and should stay that way. The tests run the programs
they compile. On Windows, the Linux ones run through WSL and are skipped without it; set
`GRAFT_REQUIRE_LINUX=1` to make that a failure.

## Before a pull request

```console
$ cargo fmt --check
$ cargo clippy --all-targets -- -D warnings
$ cargo test
```

- A change to code generation or the checker needs the random tests over more programs
  than the default 400: `GRAFT_FUZZ_CASES=3000 cargo test --release --test differential`
  on Windows, `--test linux` on Linux.
- A new language feature needs support in the reference interpreter
  (`tests/common/interp.rs`) and in the program generator
  (`tests/common/random_program.rs`). Without both, nothing checks the compiled code.
- A new error needs a code that has never been used, and a `fix` when one is certain.
- `docs/language.md` describes the whole language on one page. A change to the language is
  complete when it is described there; the programs on that page are run by the tests.
- Speed claims need numbers from `benchmarks/compare.py`.

## Where things are

| Path | What it does |
|---|---|
| `src/lexer.rs`, `parser.rs`, `parser/`, `ast.rs`, `printer.rs` | text to tree and back |
| `src/defs.rs`, `types.rs`, `check.rs`, `check/` | names, types, effects, borrows, moves |
| `src/optimize.rs`, `optimize/` | `--release` |
| `src/lower.rs`, `lower/`, `ir.rs` | the checked tree to functions over 64-bit words |
| `src/codegen.rs`, `codegen/`, `asm.rs` | those functions to x86-64 |
| `src/closure.rs`, `instance.rs` | what a program needs from the library and from generic functions |
| `src/link.rs`, `pe.rs`, `elf.rs` | executables |
| `src/session.rs`, `serve.rs`, `patch.rs`, `repair.rs` | the incremental loop, its protocol, and fixes |
| `src/ide.rs`, `ide.html` | the browser IDE |
| `src/prelude/` | the library and the runtime, written in Graft |
| `tests/programs/` | Graft programs with the output they should have |
