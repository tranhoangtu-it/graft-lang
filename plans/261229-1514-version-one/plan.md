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
