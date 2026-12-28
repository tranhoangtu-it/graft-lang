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
  than they take by default: `GRAFT_FUZZ_CASES=3000 cargo test --release --test differential`
  on Windows, `--test linux` on Linux, and `GRAFT_OWNERSHIP_CASES=2000 cargo test --release --test ownership`.
  A change to the session or to patches needs `GRAFT_SERVE_CASES=600` for `--test serve` and
  `GRAFT_SESSION_CASES=1000` for `--test session_names`. `GRAFT_FIRST_SEED` says where all of
  them start to count, and a failure names the number of its program.
- A new language feature needs support in the reference interpreter
  (`tests/common/interp.rs`) and in the program generator
  (`tests/common/random_program.rs`). Without both, nothing checks the compiled code.
- `python tests/faults.py` breaks the compiler on purpose in more than a hundred places, one after
  the other, and lists what no test notices. When a new part of the compiler has no fault in that
  list yet, add one.
- A new error needs a code that has never been used. It gets a `fix` when there is one that can
  only be right, and a fix that is a guess says so.
- `docs/language.md` describes the whole language on one page, and `docs/protocol.md` how to work
  with the compiler. A change is complete when it is described there; the programs and the session
  on these pages are run by the tests.
- Speed claims need numbers from `benchmarks/compare.py`.

## Releases

A release is a tag with the version of `Cargo.toml`, such as `v0.0.1`, and a page with that name in
`docs/release-notes/`. [`release.yml`](.github/workflows/release.yml) builds the compiler for both
systems, tries what it packed and publishes it. Started by hand, it does all of that except
publishing.

## Where things are

| Path | What it does |
|---|---|
| `src/lexer.rs`, `parser.rs`, `parser/`, `ast.rs`, `printer.rs` | text to tree and back |
| `src/defs.rs`, `types.rs`, `check.rs`, `check/` | names, types, effects, borrows, moves |
| `src/optimize.rs`, `optimize/` | `--release` |
| `src/lower.rs`, `lower/`, `ir.rs` | the checked tree to functions over 64-bit words |
| `src/codegen.rs`, `codegen/`, `asm.rs` | those functions to x86-64 |
| `src/build.rs`, `closure.rs`, `instance.rs` | what a program needs from the library and from generic functions |
| `src/link.rs`, `pe.rs`, `elf.rs` | executables |
| `src/diag.rs`, `suggest.rs`, `patch.rs`, `repair.rs` | errors, the names that were meant, patches, and fixes |
| `src/project.rs` | files and modules, reading and writing them |
| `src/session.rs`, `session/`, `serve.rs` | the incremental loop and its protocol |
| `src/testing.rs`, `runner.rs` | `graft test`, and running programs with a time limit |
| `src/ide.rs`, `ide.html` | the browser IDE |
| `src/prelude/` | the library and the runtime, written in Graft |
| `tests/programs/` | Graft programs with the output they should have |
