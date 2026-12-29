---
title: Install Graft on Windows or Linux
description: Install the Graft compiler with one line in PowerShell or a shell, check the download against its SHA-256, build it from source, or remove it again. No administrator rights are needed.
---

# Install Graft

The compiler is a single executable for x86-64 Windows or Linux that needs nothing else. There is no
build for macOS or for ARM.

{{release-note}}

## Windows

In PowerShell:

```powershell
irm https://raw.githubusercontent.com/tranhoangtu-it/graft-lang/main/install.ps1 | iex
```

The [script](../../install.ps1) downloads the newest release from GitHub, compares the SHA-256 of the
archive with the line for it in the `SHA256SUMS` of that release, and stops if they differ. It puts
`graft.exe` into `%LOCALAPPDATA%\Programs\graft`, tells you how to add that folder to your `PATH`,
and does not ask for administrator rights. Set `GRAFT_INSTALL_DIR` first for another folder.

The executable is not signed, so Windows may ask before it runs it for the first time.

## Linux

```sh
curl -fsSL https://raw.githubusercontent.com/tranhoangtu-it/graft-lang/main/install.sh | sh
```

The [script](../../install.sh) does the same and puts `graft` into `$HOME/.local/bin`, or into
`GRAFT_INSTALL_DIR`. It needs `curl` or `wget`, `tar` and `sha256sum`.

The checksum shows that the download is the file the release lists. It does not show who made the
release, and for that you have to trust the repository on GitHub.

## By hand

Take the archive for your system and `SHA256SUMS` from the
[releases page](https://github.com/tranhoangtu-it/graft-lang/releases/latest). Compare the sum with
`Get-FileHash graft-windows-x86_64.zip` or `sha256sum --check --ignore-missing SHA256SUMS`, and unpack
the archive. It holds the compiler, the documentation and sample programs.

## From source

With [Rust](https://rustup.rs) installed:

```sh
cargo install --git https://github.com/tranhoangtu-it/graft-lang
```

## First program

Put this into `hello.gft`:

```rust
fn main() { print("hello"); }
```

and run `graft run hello.gft`. `graft build hello.gft` writes an executable beside it, and
`--target linux` or `--target windows` builds for the other system.

## Removing it

Delete `graft.exe` or `graft` from the folder it was put into. The compiler keeps no settings and
no cache of its own on the computer.

## For coding agents

The repository has a [skill file](../agents/SKILL.md) for agents that read skills, and a
[few lines](../agents/AGENTS-snippet.md) to paste into the `AGENTS.md` of a project. The whole site is
also there as plain text in [llms-full.txt](llms-full.txt).
