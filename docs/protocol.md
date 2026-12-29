# Working with the compiler

This page is for whoever writes Graft from a program: an agent, an editor, a script. It describes
the errors the compiler prints, the patches it takes, and the session that keeps a project in
memory. The language itself is described in [language.md](language.md).

## Errors

`graft check <file or folder>` prints nothing when there is no error, and otherwise a few lines for
each: the message, the place and the fix. With `--json`, which `build`, `test`, `fix`, `fmt` and
`patch` know as well, it prints one JSON object. The exit code is 0 when there are no errors, 1 when
there are some, and 2 when the command itself could not be carried out; the object has an `error`
then instead of `diagnostics`.

```json
{"ok":false,"errors":1,"diagnostics":[{
  "code":"E0301","severity":"error",
  "message":"`greet` calls `print` which has effect `io`, but `greet` does not declare it",
  "file":"hello.gft",
  "span":{"start":{"line":2,"col":5},"end":{"line":2,"col":13}},
  "node":"greet/body/0/expr",
  "fix":{"description":"declare effect `io` on `greet`","sure":true,"patch":[
    {"op":"replace","at":"greet/effects","expect_hash":"045edc2c665f4acf",
     "expect_item":"146d649406d5561d","with":"uses io"}]}}]}
```

`node` says where the error is in the tree, `span` where it is in the text, with lines and columns
counted from 1. A `fix` has a patch that can be sent back as it is. `sure` is `false` when the
compiler only guesses, for example at the name that was meant. `graft fix` applies the fixes that
are sure, checks again and goes on until none is left; the guesses stay in its report. The option
`--fix` of `check`, `build`, `run` and `test` does the same before the command goes on.

Some of the sure fixes only say what is plain anyway: a missing `mut` or `&mut`, a value that has to
be copied, an effect that has to be declared, a whole number where one with a point belongs. If a
program has no other errors, `check`, `build`, `run` and `test` read it as if these were fixed and leave
the file as it is. `check` says so in a note. With `--json` every error is reported.

A file with several syntax errors reports the first one of each item. As long as there are syntax
errors, nothing else is checked.

Every kind of error has a code that keeps its meaning:

| Codes | What they are about |
|---|---|
| `E0001` to `E0009` | the text: characters, tokens, numbers, literals, comments, nesting, names |
| `E0101` to `E0104` | names: unknown variables, functions and variants, and names used twice |
| `E0201` to `E0213` | values: types that do not fit, wrong numbers of arguments, missing results, templates, constants, values nobody uses |
| `E0301` to `E0303` | effects |
| `E0401` to `E0409` | borrows and places: where a borrow can stand, what disturbs one, what cannot be indexed, what is too large |
| `E0501` to `E0515` | structs, enums, traits and type names, and what a type lacks for a trait |
| `E0602` to `E0605` | values that were moved away |
| `E0701` to `E0707` | `match` and patterns |
| `E0801`, `E0802` | `?` |
| `E0900` to `E0910` | patches that were refused |

## Nodes

A program is a tree, and `graft tree <file or folder>` lists its nodes, one on each line: the path,
the kind, the value, a hash, and the comments, separated by tabs. A path starts with the name of a
function, a type or a constant, with its module if it has one, and goes on with what each part is
called in its parent: `shapes::area/body/0/value/lhs`. Parts without a name of their own, such as
the statements of a block and the arguments of a call, are numbered from 0. When two items have the
same name, the name means the first one; the other is reached by its position among all items, as
in `#7/body`.

The hash covers everything below a node except comments and spaces. A node with the same hash has
not changed.

## Patches

A patch is a list of operations. They are applied in order, and either all of them are or none.

| Operation | What it does |
|---|---|
| `{"op":"replace","at":PATH,"expect_hash":HASH,"with":TEXT}` | puts the text in the place of the node |
| `{"op":"delete","at":PATH,"expect_hash":HASH}` | takes out an item, a statement, an arm, a field, a variant or a parameter |
| `{"op":"insert","at":PATH,"expect_hash":HASH,"index":N,"with":TEXT}` | adds a statement to a block, an arm to a `match`, a field to a struct or a struct literal, a variant to an enum, or a parameter to `params`; without `index` at the end |
| `{"op":"insert","at":"shapes::","with":TEXT}` | adds an item at the end of a module; `""` is the root |
| `{"op":"insert","at":"","index":N,"with":TEXT}` | adds an item at a position among all items, to the file of the item before it |

`expect_hash` is the hash the node had when the patch was made. If it has another one now, the patch
was made for other code and is refused with `E0902`. `expect_item`, the hash of the whole item, can
be given as well. It notices when something else in the item has changed, so that the path could
mean another node that looks the same. The fixes of the compiler carry both. Within one patch it is
compared with the item before the first operation, so several fixes from one check can be sent
together in one patch.

The text has to be what stands in that place: an expression for an expression, a pattern for a
pattern, a whole function for a function. Comments above it are part of it. If it has none, those
that were there stay. After the patch, the item gets its canonical form, the one `graft fmt` writes.

`graft patch <file or folder> <patch.json>` applies a patch and writes the files it changes, and `-`
in the place of the file reads it from the standard input. It also accepts a single operation, a
diagnostic with a fix, or a whole report of `graft check`, of which it applies the first fix.

## Sessions

`graft serve` keeps a project in memory and answers one JSON object for each line of input. A change
of one function then costs the work of one function, not that of the project.

| Request | Answer, besides `ok` and `us` |
|---|---|
| `{"cmd":"open","path":PATH}` | reads a file or a folder: `functions`, `errors`, `diagnostics` |
| `{"cmd":"check"}` | `errors`, `diagnostics`; `ok` is `false` when there are any |
| `{"cmd":"patch","patch":[..]}` | `applied`, `rechecked`, `errors`, `diagnostics` |
| `{"cmd":"fix"}` | applies every sure fix until none is left: `fixed`, `errors`, `diagnostics` |
| `{"cmd":"tree","fn":NAME}` | `nodes`, each with `path`, `kind`, `value`, `hash`, and `comments` and `end_comments` if there are some |
| `{"cmd":"print","fn":NAME}` | `text`, the item in canonical form |
| `{"cmd":"outline"}` | `files`, and `functions` with `id`, `name`, `kind`, `file`, `line`, `lines`, `errors`, `duplicate` |
| `{"cmd":"parse","text":TEXT}` | checks the syntax of one item: `code`, `message` and `span` if it is wrong |
| `{"cmd":"build","out":PATH}` | writes an executable: `output`, `bytes`, `functions`, `regenerated` |
| `{"cmd":"run"}` | builds and runs: `exit`, `stdout`, `stderr`, `timed_out`, `truncated`, `run_us`; `args`, `stdin`, `timeout_ms` (5,000 if not given) and `out` are optional |
| `{"cmd":"save"}` | writes the files that changed: `files`, how many, and `written`, their paths |
| `{"cmd":"shutdown"}` | ends the session |

`us` is the time the answer took, in microseconds. When something goes wrong with the request
itself, `ok` is `false` and `error` says why; the session goes on with the project as it was.

`fn` takes the name of any item, also `#7`. Positions in diagnostics refer to the canonical text of
a file, which is what `save` writes. Nothing is written before `save`, and `save` refuses, without
writing anything, if somebody else changed one of the files since they were read.

This is a whole session. The project is the file `hello.gft` from the start of this page, in which
`greet` prints without saying so. Lines that start with `>` are requests, those with `<` answers;
long answers are folded here.

```console
> {"cmd":"open","path":"hello.gft"}
< {"ok":true,"functions":2,"errors":1,"diagnostics":[{"code":"E0301","severity":"error",
  "message":"`greet` calls `print` which has effect `io`, but `greet` does not declare it",
  "file":"hello.gft","span":{"start":{"line":1,"col":20},"end":{"line":1,"col":28}},
  "node":"greet/body/0/expr",
  "fix":{"description":"declare effect `io` on `greet`","sure":true,
  "patch":[{"op":"replace","at":"greet/effects","expect_hash":"045edc2c665f4acf",
  "expect_item":"146d649406d5561d","with":"uses io"}]}}],"us":1210}
> {"cmd":"patch","patch":[{"op":"replace","at":"greet/effects","expect_hash":"045edc2c665f4acf",
  "with":"uses io"},{"op":"insert","at":"","with":"// Twice as much.\nfn twice(n: i64) -> i64 {\n    n * 2\n}"}]}
< {"ok":true,"applied":2,"rechecked":3,"errors":0,"diagnostics":[],"us":95}
> {"cmd":"print","fn":"twice"}
< {"ok":true,"text":"// Twice as much.\nfn twice(n: i64) -> i64 { n * 2 }\n","us":4}
> {"cmd":"run"}
< {"ok":true,"exit":0,"timed_out":false,"stdout":"7\n","stderr":"","truncated":false,
  "run_us":9300,"bytes":9216,"regenerated":3,"us":14100}
> {"cmd":"save"}
< {"ok":true,"files":1,"written":["hello.gft"],"us":640}
> {"cmd":"shutdown"}
< {"ok":true,"us":1}
```

## For assistants: `graft mcp`

`graft mcp` offers the compiler to an assistant through the
[Model Context Protocol](https://modelcontextprotocol.io), over standard input and output. The
assistant gets four tools and needs to know no commands:

| Tool | What it does |
|---|---|
| `graft_guide` | gives the language on one page, a topic of the reference, or a program of the cookbook |
| `graft_check` | looks for errors in a text or a path, and repairs them with `fix` |
| `graft_run` | compiles a text or a path, runs it with `args` and `stdin`, and gives what it prints |
| `graft_test` | runs the functions whose names start with `test_` |

In Claude Code it is added with `claude mcp add graft -- graft mcp`. Other programs that know the
protocol, such as Cursor or VS Code, take an entry like this one in their configuration:

```json
{ "mcpServers": { "graft": { "command": "graft", "args": ["mcp"] } } }
```

`graft_run` runs what the assistant has written, on your computer and with your rights, just as if the
assistant had used the command line. It stops a program after ten seconds, or after `timeout_ms`.
