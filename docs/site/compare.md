---
title: Graft compared with C, Rust and Go, with measurements
description: Measured build times and running times of Graft, C, Rust and Go on the same programs, how to repeat the measurements, and when each language is the better choice.
---

# Graft compared with C, Rust and Go

C, Go and Rust are mature languages that do far more than Graft, and Graft can build quickly partly
because it does less. The tables below show what that brings and what it costs. They were
measured on {{date}} on one Windows 11 computer with a Ryzen 7 7800X3D, with
{{versions}}. The fastest of several runs counts. Another computer, system or version will give
other numbers.

## Build time

The test project has 10,000 very small functions in one package. This suits Graft, and it suits the
others less than a real project would, which is divided into packages or crates so that far less is
rebuilt after a change.

{{table:build}}

Every number includes starting the compiler. `graft build` keeps nothing between two runs and builds
the whole project in both columns. The session of `graft serve` stays in memory, and after a change to
one function it had the errors after {{ms:edit.Graft, `graft serve`.check}} and a new executable after
{{ms:edit.Graft, `graft serve`.build}}. The other tools in the table were not run as servers, so those two
numbers have nothing here to be compared with. Language servers such as rust-analyzer and gopls have
not been measured, and neither have other compilers that are known to be quick, Tiny C Compiler for
one.

For a program of a few lines, the times were these.

{{table:small}}

## Running speed

With `--release`, Graft took {{ratio:go:min}} to {{ratio:go:max}} times as long as Go on these
{{run-programs}} programs, and {{ratio:min}} to {{ratio:max}} times as long as the fastest of all four
others. The compilers for C and Rust do more: they work on several numbers at once and know many more
ways to rewrite a loop, which shows most in the product of two matrices.

{{table:run}}

The library of C has no map, so C is left out where one is needed. Every version of a program does the
same work in the same way, with what the library of its language offers. These are small programs, and a
large one can behave quite differently.

## Agents writing programs

Agents ({{agents:model}}) were given eight problems of the kind that comes up at work, such as the bill
of a car park, the rules of a packet filter, a search with patterns or the windows on a screen, and were
to solve all of them in Graft, Rust or Go, three agents for each language. The ones for Graft had not
seen it before and were given the [one page guide](../guide.md). The programs were then run with 82
inputs the agents had not seen, among them the largest ones allowed.

{{table:agents}}

All programs in all three languages gave the right answers. The tokens are those beyond what every agent
starts with, and for Graft they include the guide. The agents with Graft wrote the fewest lines. They
used more tokens and more time than the ones with Rust, mostly because two of the three tried their
programs with large inputs of their own before they trusted them.

This is a small experiment with one family of models. An earlier one had mathematical problems, and there
the agents with Graft wrote more lines than the others; the language and the guide have changed since.
The scripts, the problems, the programs and the results of both are in
[`benchmarks/agents`](../../benchmarks/agents).

## Repeating the measurements

Clone the repository, install the compilers you want to compare with, and run

```console
$ cargo build --release
$ python benchmarks/compare.py run
$ python benchmarks/compare.py build
$ python benchmarks/compare.py edit
```

The script leaves out a language whose compiler it does not find. It writes what it measured to
[`benchmarks/results`](../../benchmarks/results), and the tables on this page are made from those
files.

## Which to choose

For most projects one of the other three is the right choice. Rust gives speed and memory safety
together and has crates.io. Go is quick to learn, has a large standard library and builds for many
systems. C runs practically everywhere and has decades of libraries. All three run on macOS and on
ARM, where Graft does not, and they have been stable for years.

Graft is worth trying for a command line tool, a small server or a computation on x86-64 Windows or
Linux that needs only a standard library, especially when an agent writes it and builds it over and
over. What it does not have is listed under [limits](../language.md#limits).
