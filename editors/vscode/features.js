// What the editor asks, turned into requests of the protocol and the answers back into
// what VS Code takes.
'use strict';

const vscode = require('vscode');

const GRAFT = { language: 'graft' };

const position = (p) => ({ line: p.line, character: p.character });
const range = (r) => new vscode.Range(r.start.line, r.start.character, r.end.line, r.end.character);
const location = (l) => new vscode.Location(vscode.Uri.parse(l.uri), range(l.range));
const markdown = (value) => new vscode.MarkdownString(typeof value === 'string' ? value : value.value);
const textEdit = (e) => vscode.TextEdit.replace(range(e.range), e.newText);
const about = (document) => ({ textDocument: { uri: document.uri.toString() } });
const at = (document, p) => ({ ...about(document), position: position(p) });

function workspaceEdit(edit) {
  const result = new vscode.WorkspaceEdit();
  for (const [uri, edits] of Object.entries((edit && edit.changes) || {})) {
    result.set(vscode.Uri.parse(uri), edits.map(textEdit));
  }
  return result;
}

// The protocol counts the kinds of symbols and completions from 1, VS Code from 0.
const symbolKind = (kind) => kind - 1;

function documentSymbol(s) {
  const symbol = new vscode.DocumentSymbol(
    s.name,
    '',
    symbolKind(s.kind),
    range(s.range),
    range(s.selectionRange),
  );
  symbol.children = (s.children || []).map(documentSymbol);
  return symbol;
}

function completionItem(c) {
  const item = new vscode.CompletionItem(c.label, c.kind - 1);
  item.detail = c.detail;
  item.sortText = c.sortText;
  if (c.documentation) {
    item.documentation = markdown(c.documentation);
  }
  return item;
}

function signatureHelp(help) {
  if (!help) {
    return undefined;
  }
  const result = new vscode.SignatureHelp();
  result.activeSignature = help.activeSignature;
  result.activeParameter = help.activeParameter;
  result.signatures = help.signatures.map((s) => {
    const signature = new vscode.SignatureInformation(s.label, markdown(s.documentation || ''));
    signature.parameters = s.parameters.map((p) => new vscode.ParameterInformation(p.label));
    return signature;
  });
  return result;
}

function codeAction(a) {
  const kind = a.kind.startsWith('source.fixAll')
    ? vscode.CodeActionKind.SourceFixAll.append('graft')
    : vscode.CodeActionKind.QuickFix;
  const action = new vscode.CodeAction(a.title, kind);
  action.isPreferred = a.isPreferred;
  action.edit = workspaceEdit(a.edit);
  return action;
}

function register(context, server) {
  const ask = (method, params, token) => (server() ? server().request(method, params, token) : Promise.resolve(null));
  const languages = vscode.languages;
  context.subscriptions.push(
    languages.registerHoverProvider(GRAFT, {
      async provideHover(document, p, token) {
        const found = await ask('textDocument/hover', at(document, p), token);
        return found ? new vscode.Hover(markdown(found.contents), range(found.range)) : undefined;
      },
    }),
    languages.registerDefinitionProvider(GRAFT, {
      async provideDefinition(document, p, token) {
        const found = await ask('textDocument/definition', at(document, p), token);
        return (found || []).map(location);
      },
    }),
    languages.registerReferenceProvider(GRAFT, {
      async provideReferences(document, p, options, token) {
        const params = { ...at(document, p), context: { includeDeclaration: options.includeDeclaration } };
        const found = await ask('textDocument/references', params, token);
        return (found || []).map(location);
      },
    }),
    languages.registerDocumentHighlightProvider(GRAFT, {
      async provideDocumentHighlights(document, p, token) {
        const found = await ask('textDocument/documentHighlight', at(document, p), token);
        return (found || []).map((h) => new vscode.DocumentHighlight(range(h.range)));
      },
    }),
    languages.registerDocumentSymbolProvider(GRAFT, {
      async provideDocumentSymbols(document, token) {
        const found = await ask('textDocument/documentSymbol', about(document), token);
        return (found || []).map(documentSymbol);
      },
    }),
    languages.registerWorkspaceSymbolProvider({
      async provideWorkspaceSymbols(query, token) {
        const found = await ask('workspace/symbol', { query }, token);
        return (found || []).map(
          (s) => new vscode.SymbolInformation(s.name, symbolKind(s.kind), '', location(s.location)),
        );
      },
    }),
    languages.registerCompletionItemProvider(
      GRAFT,
      {
        async provideCompletionItems(document, p, token) {
          const found = await ask('textDocument/completion', at(document, p), token);
          return ((found && found.items) || []).map(completionItem);
        },
      },
      '.',
      ':',
    ),
    languages.registerSignatureHelpProvider(
      GRAFT,
      {
        async provideSignatureHelp(document, p, token) {
          return signatureHelp(await ask('textDocument/signatureHelp', at(document, p), token));
        },
      },
      '(',
      ',',
    ),
    languages.registerDocumentFormattingEditProvider(GRAFT, {
      async provideDocumentFormattingEdits(document, options, token) {
        const params = { ...about(document), options };
        const found = await ask('textDocument/formatting', params, token);
        return (found || []).map(textEdit);
      },
    }),
    languages.registerCodeActionsProvider(
      GRAFT,
      {
        async provideCodeActions(document, selected, info, token) {
          const params = {
            ...about(document),
            range: { start: position(selected.start), end: position(selected.end) },
            context: { diagnostics: [], only: info.only ? [info.only.value] : undefined },
          };
          const found = await ask('textDocument/codeAction', params, token);
          return (found || []).map(codeAction);
        },
      },
      {
        providedCodeActionKinds: [
          vscode.CodeActionKind.QuickFix,
          vscode.CodeActionKind.SourceFixAll.append('graft'),
        ],
      },
    ),
    languages.registerRenameProvider(GRAFT, {
      async prepareRename(document, p, token) {
        const found = await ask('textDocument/prepareRename', at(document, p), token);
        if (!found) {
          throw new Error('There is no name here that can be changed.');
        }
        return range(found);
      },
      async provideRenameEdits(document, p, newName, token) {
        const params = { ...at(document, p), newName };
        return workspaceEdit(await ask('textDocument/rename', params, token));
      },
    }),
  );
}

module.exports = { register };
