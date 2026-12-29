## Graft

Programs in `.gft` files are written in Graft, a compiled language that reads ordinary Rust without
trait objects, macros of your own, threads and crates, and lets you leave out `use`, `&`, `mut`,
`.clone()` and `.collect()`. Run `graft guide` once before you write any, and `graft guide examples`
when you want a program to start from.

After a change, run `graft check --fix <file or folder>`, then `graft test <file or folder>`, then
`graft run <file or folder>`. Read what `check` prints before you edit again, since it often says
what to write. Do not add `.rs` files or a `Cargo.toml` for these programs.
