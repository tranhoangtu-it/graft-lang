---
title: Graft, a compiled language that reads ordinary Rust
description: Graft is a small compiled language for command line programs. It reads most of ordinary Rust, builds native executables for Windows and Linux in milliseconds, and reports errors with patches that coding agents can apply.
---

# Graft

Graft is a small compiled language for command line programs and servers. It reads most of what an
ordinary Rust program is made of and lets you leave out much of what Rust asks you to write: imports, most borrows
and copies, `.iter()` and `.collect()`. The compiler turns a program into a native executable for
Windows or Linux on x86-64. It is one program without dependencies, written for the short loop of
changing, checking and running that a coding agent goes through many times a day.

The language is young. It is an experiment under the MIT license, the pages here describe version
{{version}}, and the language may still change.

## What it is good for

Graft fits a command line tool that reads files or standard input, computes something and prints the
result, and that you would like to ship as one small executable. It fits a small web service with JSON,
which can get new code while it runs. It fits a loop in which the program
is built after every change, because a build takes little time: in our measurements a project of
10,000 small functions was built from nothing in {{ms:build.Graft.10000}}, and after a change to one
function in {{ms:edit.Graft, one process per step.build}}. The [comparison](compare.md) says how that
was measured and how to repeat it.

It also fits work done by an agent. Errors can be had as JSON with patches that repair them,
`graft serve` keeps a project in memory between edits, and `graft guide` prints the whole language on
one page without a network. Someone who knows Rust can usually write a program without learning
anything first.

## When another language is the better choice

Choose something else if you need macOS or an ARM processor, since Graft builds for neither. Choose
something else if your program leans on a large set of ready libraries, since Graft has little beyond its
standard library, or if it needs a graphical interface. Rust, Go, C and many other
languages have years of stability and of use behind them, and Graft has none of that yet. If
speed is what matters most, look at the numbers first: on {{run-programs}} small programs, Graft took
{{ratio:min}} to {{ratio:max}} times as long as the fastest of C, Rust and Go. What the language itself lacks is listed under
[limits](../language.md#limits).

## An example

{{recipe:word-count}}

The [cookbook](cookbook.md) has {{recipes}} complete programs like this one.

## A mistake, and what the compiler says

```rust
fn main() {
    let names = ["ada", "linus"];
    let total = 0;
    for name in names { total += name.len(); }
    print(totl);
}
```

```console
$ graft check --fix totals.gft
fixed totals.gft:4 [E0203]: declare `total` with `let mut`
error[E0101]: unknown variable `totl`
  --> totals.gft:5:11
  maybe: did you mean `total`?
```

The first mistake has only one sensible repair, so the compiler made it. The second is a guess, so
it is left to whoever wrote the program. With `--json`, both come as data with the patch that would
change the program.

## Try it

On Windows, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/tranhoangtu-it/graft-lang/main/install.ps1 | iex
```

On Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/tranhoangtu-it/graft-lang/main/install.sh | sh
```

{{release-note}}

Then `graft guide` prints the language on one page, and the [install page](install.md) says what the
scripts do.

## Checking what is said here

Everything on these pages comes from the [repository](https://github.com/tranhoangtu-it/graft-lang).
The measurements and the scripts that made them are in
[`benchmarks/`](../../benchmarks), the programs of the cookbook are compiled and run by a test, and
so are the programs of the language reference. The test suite also compiles {{rust-programs}}
programs that were written as Rust, with `--fix`, and compares what they print with what the same
programs print when `rustc` compiles them.
