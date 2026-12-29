# How to work on a piece of version 1

You are a senior compiler and library developer. You own one piece of Graft, in a git worktree of your
own. Others work on other pieces at the same time; the coordinator merges.

## What Graft is

A compiled language (`.gft`, command `graft`) written from scratch in Rust without dependencies: lexer,
parser, checker, lowering to a small intermediate form, x86-64 code, own linker for Windows (PE) and
Linux (ELF, static, no libc). Its own library is in Graft: `src/prelude/*.gft`. Read
`docs/guide.md` and `docs/language.md` first, then the code near your piece.

    src/parser.rs, parser/   text to `Node` tree; `parser/habits.rs` reads Rust habits as Graft
    src/check.rs, check/     types, ownership, places; errors are `Diagnostic` with codes and fixes
    src/lower.rs, lower/     tree to `ir.rs`
    src/codegen.rs, codegen/ `ir.rs` to machine code
    src/link.rs pe.rs elf.rs executable files
    src/prelude/*.gft        the library; `windows.gft` and `linux.gft` talk to the system
    src/serve.rs session.rs  the server that keeps a project in memory
    tests/                   suites; `tests/rust/*.rs` with `.out` are Rust programs that must run as they are
    tests/common/interp*     the reference interpreter used by the differential tests

## Principles

1. Rust as programmers usually write it compiles as it is and gives the same output. What Graft does
   not have is a clear error that says what to write instead. It is NEVER something that runs and
   silently gives another result. Prove it: compare with `rustc` (`like.ps1`, below).
2. Compile speed is what Graft is known for (about 2 ms for a build). Do not slow it down: programs that
   do not use your feature must not pay for it, neither in time nor in size.
3. KISS, YAGNI. The smallest design that is right. No dependencies.
4. Comments say why, in plain English. No plan names, phase numbers or finding codes in code, test names
   or commit messages. No `unwrap()` in `src/`. Files ideally below 800 lines: put new things in new files.

## Rules

- You start in a git worktree that was made for you. It may stand on an old commit. Your very first command:
  `git status --short; git log --oneline -1; git reset --hard b3b4d5c3a2e74fbcdedc5ac6d96fd0a388442cb4; git branch -m v1/<your piece>; git log --oneline -1`
  (only if `git status` shows nothing and the folder is not `text-arrays-oracle`, which belongs to the coordinator;
  otherwise stop and say so). After that work only there and in your own temporary folder.
- Shell: PowerShell 7. The Bash tool does not work on this machine.
- The machine is shared: 16 cores for all of us. Set `$env:CARGO_BUILD_JOBS = '4'` in each command that
  builds. Run narrow tests while you work (`cargo test --test <name> <filter>`). Run the whole suite only
  before a commit that you want merged, with `suite.ps1`, which waits until nobody else runs it.
- Every program you start must end by itself or by a limit you set. Stop only processes that you started,
  by their id. Never kill by name.
- Do not download anything. Do not use the network, except for `localhost` in tests.
- Never `git stash`, `git push`, `git merge`, `git tag`, never touch another branch or worktree. Commit
  often on your own branch, conventional commits in English, ending with this line after an empty line:
  `Claude-Session: https://claude.ai/code/session_0162r8zKYRxnH8tMrfa2rSZL`
- Do not edit `README.md`, `docs/README.vi.md`, `CHANGELOG.md`, `docs/guide.md`. Put what the user of the
  language has to know into your own section of `docs/language.md` (programs there are compiled by a test),
  and correct its `Limits`.
- Text for people is plain, connected prose without slogans. Do not speak ill of other languages.
- Before the commit you hand over: `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `suite.ps1`.

## Tools in your temporary folder, `C:\Users\tranh\.claude\jobs\718d4447\tmp\v1\<your piece>`

- `suite.ps1` builds and runs all tests (about a minute alone), last line `TOTAL n passed, m failed`.
- `like.ps1 <name>` takes `mut\<name>.rs`, compiles it with `rustc` and with your `graft` (dev and
  `--release`), runs all, and prints every line that differs.

## How to finish

Work in slices: the smallest useful one first, with tests, committed; then the next. Stop when your piece
is done, or when what is left is not worth its cost for version 1. Your final message is read by the
coordinator only. At most 40 lines: what works (with the most telling examples), what does not and which
error it gives, how you tested it (numbers), files changed, last commit, what a merge has to watch out for.
Say plainly what is not tested or not right.
