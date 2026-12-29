# Graft in your editor

Everything an editor needs is in the compiler: `graft lsp` is a language server that speaks over
standard input and output. It shows the errors of `graft check` while you type, offers the fixes the
compiler has for them, formats like `graft fmt`, and answers for hover, completion, signatures,
definitions, references, symbols and renaming. A folder with a `main.gft` is one project, the
outermost such folder if there are several; any other file stands for itself.

Put `graft` on your `PATH` first, or write its whole path where the settings below say `graft`.

## VS Code

The extension is in [`vscode`](vscode). It is plain JavaScript with no packages to install and
nothing to build. To use it, copy the folder into your extensions folder and start VS Code again:

```sh
# Linux and macOS
cp -r editors/vscode ~/.vscode/extensions/graft-1.0.0
```

```powershell
# Windows
Copy-Item -Recurse editors\vscode "$env:USERPROFILE\.vscode\extensions\graft-1.0.0"
```

It adds highlighting, the language server and the commands *Graft: Run*, *Graft: Run with hot
reload* and *Graft: Test*, which are also in the run menu of a `.gft` file. If `graft` is not on the
`PATH`, set `graft.path`.

The setups below have not been tried with the editors themselves. They use nothing but what each
editor documents for adding a language server.

## Neovim 0.11 or later

```lua
vim.filetype.add({ extension = { gft = 'graft' } })
vim.lsp.config('graft', {
  cmd = { 'graft', 'lsp' },
  filetypes = { 'graft' },
  root_markers = { 'main.gft', '.git' },
})
vim.lsp.enable('graft')
-- There is no Graft syntax for Vim; that of Rust is close.
vim.api.nvim_create_autocmd('FileType', { pattern = 'graft', command = 'setlocal syntax=rust' })
```

## Helix

In `languages.toml`:

```toml
[language-server.graft]
command = "graft"
args = ["lsp"]

[[language]]
name = "graft"
scope = "source.graft"
file-types = ["gft"]
roots = ["main.gft"]
comment-token = "//"
block-comment-tokens = { start = "/*", end = "*/" }
indent = { tab-width = 4, unit = "    " }
language-servers = ["graft"]
```

For highlighting, put the single line `; inherits: rust` into
`runtime/queries/graft/highlights.scm` and add `grammar = "rust"` to the language above.

## Zed

Zed takes new languages only from extensions, and there is none for Graft yet. In a project that is
all Graft you can let Graft stand in for the Rust server, in `.zed/settings.json` of the project:

```json
{
  "file_types": { "Rust": ["gft"] },
  "lsp": {
    "rust-analyzer": {
      "binary": { "path": "graft", "arguments": ["lsp"] }
    }
  }
}
```

## Sublime Text

With the package [LSP](https://packagecontrol.io/packages/LSP), save this as `Graft.sublime-syntax`
in your `Packages/User` folder:

```yaml
%YAML 1.2
---
name: Graft
file_extensions: [gft]
scope: source.graft
contexts:
  main:
    - include: scope:source.rust
```

and add to the settings of LSP:

```json
{
  "clients": {
    "graft": {
      "enabled": true,
      "command": ["graft", "lsp"],
      "selector": "source.graft"
    }
  }
}
```
