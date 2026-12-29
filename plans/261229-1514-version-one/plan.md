# Version 1: Graft for real programs

Status: in progress (started 2026-12-29)

Goal: a person or an agent can write in Graft what they would write today in Go, Rust or Python for the
command line and for servers, find out about it by themselves, and install it with one command.

## Pieces

| Piece | Branch | What it brings | State |
|---|---|---|---|
| Hot reload | `worktree-text-arrays-oracle` | `graft run --hot`: changed functions and running loops take over | functions work, loops in progress |
| Trait objects | `v1/trait-objects` | `dyn Trait` in boxes, lists, borrows | open |
| Iterators and errors | `v1/iterators-errors` | own iterators, `impl Iterator`, `From` with `?`, `&mut` results, `{:#?}` | open |
| Threads | `v1/threads` | `thread::spawn`, `scope`, channels, `Arc`, `Mutex`, atomics | after system calls by name |
| Network | `v1/network` | TCP, UDP, HTTP server and client | after system calls by name |
| System and JSON | `v1/system-json` | JSON, processes, time, environment, paths, large files | after system calls by name |
| Editors | `v1/editors` | `graft lsp`, VS Code extension, grammar | open |
| Packages | `v1/packages` | `graft new`, `graft add`, `graft.toml`, lock file | open |
| Site for people and agents | `v1/site` | documentation site, `llms.txt`, cookbook, `graft guide`, install scripts | open |
| Later in this version | | call chain in runtime errors, faster code, C functions | open |

## Done when

- each piece has tests on Windows and Linux, and the whole suite is green after merging
- a server, a command line tool and a data program from the cookbook run as they stand
- a new measurement with agents (unseen problems) is recorded next to Rust and Go
- README, language reference and site say what is there and nothing more

## Needs the user

Pushing to `main`, the release, the site going public, and anything published to a package registry.


## Where the work stands (2026-12-29, 18:30)

On `worktree-text-arrays-oracle`: everything of the pieces site, packages, system and JSON, editors, network, trait
objects, iterators and errors, threads; hot reload; `static`s with locks, `LazyLock`, `OnceLock`; `impl Drop`; `dbg!`.

Not merged yet, each on its own branch:

- `v1/speed`: the optimiser for `--release`, with threads and statics merged in. 3,200 random programs ran without a
  difference. Still to do there: programs with threads 300 times on both systems, compile times, a review of the
  last commits, which nobody has looked at.
- `v1/everyday-rust`: `{:#?}`, list patterns, `Index`, operators, `Rc<RefCell>`, `Cell`, `Weak`, returned lambdas.
  Still to do there: a cloned closure needs a state of its own (a silent difference), const generics,
  iterators kept in structs, `macro_rules!`, `impl AsRef<Path>`.

Then, on this branch:

1. `mod name;` is to be skipped, `#[cfg(test)] mod tests { #[test] fn .. }` to be read as test functions, and `-> !` to
   be a result that never comes.
2. An error about a copy that cannot be made names no line.
3. All tests on Linux, `python tests/faults.py`, a scan of all sample programs with Defender, benchmarks.
4. The measurement with agents on the problems that nobody has seen yet.
5. README, comparison and FAQ with the new numbers: they still say that Go is faster.
6. Version 1.0.0. The user decides about `main`, the release, the site and package registries.
