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
- Speed claims need numbers from `benchmarks/compare.py`.

## Where things are

| Path | What it does |
|---|---|
| `src/lexer.rs`, `parser.rs`, `ast.rs`, `printer.rs` | text to tree and back |
| `src/check*.rs`, `ownership.rs` | types, effects, borrows, moves |
| `src/optimize.rs`, `optimize/` | `--release` |
| `src/lower.rs`, `codegen.rs`, `codegen/`, `asm.rs` | tree to x86-64 |
| `src/link.rs`, `pe.rs`, `elf.rs` | executables |
| `src/session.rs`, `serve.rs`, `patch.rs` | the incremental loop and its protocol |
| `src/ide.rs`, `ide.html` | the browser IDE |
| `src/prelude.gft` | the memory allocator, written in Graft |
