# Version 1: Graft for real programs

Status: in progress (started 2026-12-29)

Goal: a person or an agent can write in Graft what they would write today in Go, Rust or Python for the
command line and for servers, find out about it by themselves, and install it with one command.

## Pieces

All of these are merged into `worktree-text-arrays-oracle`; their branches are gone.

| Piece | What it brings |
|---|---|
| Hot reload | `graft run --hot`: changed functions, loops and lambdas take over while the program runs |
| Trait objects | `dyn Trait` in boxes, lists, borrows |
| Iterators and errors | own iterators, `impl Iterator`, `From` with `?`, `&mut` results, `{:#?}` |
| Threads | `thread::spawn`, `scope`, channels, `Arc`, `Mutex`, atomics, `par_map` |
| Network | TCP, UDP, HTTP server and client |
| System and JSON | JSON, processes, time, environment, paths, large files |
| Editors | `graft lsp`, VS Code extension, grammar |
| Packages | `graft new`, `graft add`, `graft.toml`, lock file |
| Site for people and agents | documentation site, `llms.txt`, cookbook, `graft guide`, install scripts |
| Speed | an optimiser for `--release` that keeps values in registers |
| Everyday Rust | modules, imports, tests, statics, `Drop`, `Index`, operators, `Rc<RefCell>`, readers and writers by trait |
| 128-bit integers | `u128` and `i128` as types of two words |
| Places | `&mut list[a..b]`, `chunks_mut`, `ref mut`, patterns over what is lent |
| Unicode | classes of characters, cases of texts and white space as Rust has them |

## Done when

- each piece has tests on Windows and Linux, and the whole suite is green after merging
- a server, a command line tool and a data program from the cookbook run as they stand
- a new measurement with agents (unseen problems) is recorded next to Rust and Go
- README, language reference and site say what is there and nothing more

## Needs the user

Pushing to `main`, the release, the site going public, and anything published to a package registry.


## Where the work stands (2026-12-29, 23:50)

Head of `worktree-text-arrays-oracle` after the merges of `v1/everyday-rust` and `v1/u128`. On it:

- Windows suite: 406 passed, 0 failed. Linux, built and run there: 383 passed, 0 failed.
- Agents (nine, Sonnet, eight unseen everyday problems, 82 hidden inputs): 24 of 24 right in Graft, Rust and
  Go; Graft has the fewest lines (863 against 953 and 1,042 per agent) and more tokens and time than Rust.
  The 24 programs written in Rust also run unchanged under Graft. Kept in `benchmarks/agents/everyday`.
- Speed on the quiet machine: `--release` takes 0.6 to 1.1 times as long as Go on twelve programs; 10,000
  functions build in 273 ms; in `graft serve` an edit is checked in 0.15 ms and built in 2.9 ms.
- Found on the way and fixed, each of them a result that differed from Rust without a word: a part of a list
  under a name was a copy, `ref mut` and `let P { n, s } = r` gave copies, `append(&mut b)` left `b` full,
  `(&mut it).take(n)` took nothing, `is_numeric` and the like knew ASCII only, a float beyond an `i64` became
  the least one, `i64::try_from(u64::MAX)` was `Ok(-1)`.
- `tests/faults.py` left programs running that a fault had made endless (ten of them took ten cores for two
  hours). It ends them now.

Still open: the run of all 146 faults, programs with threads 300 times on Linux, a scan with Defender, and then
README, site and release notes with the last numbers.

## After version 1

- `c.to_uppercase()` of a character that becomes several, `{:?}` of characters that cannot be seen
- `usize::MAX`, and small integers that stop at their size
- a `&mut` kept in a struct, which Rust tests often do with writers
- `split_at_mut`, parts of lists for threads
- macOS and ARM, TLS on Linux, a registry of packages
