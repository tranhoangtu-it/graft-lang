// The process `graft lsp` and the messages to and from it: JSON-RPC with a
// `Content-Length` before every message.
'use strict';

const vscode = require('vscode');
const { spawn } = require('child_process');

const isGraft = (document) => document.languageId === 'graft';

const range = (r) => ({
  start: { line: r.start.line, character: r.start.character },
  end: { line: r.end.line, character: r.end.character },
});

class Server {
  constructor(program, output, missing) {
    this.program = program;
    this.output = output;
    this.missing = missing;
    this.waiting = new Map();
    this.next = 0;
    this.buffer = Buffer.alloc(0);
    this.process = undefined;
    this.diagnostics = vscode.languages.createDiagnosticCollection('graft');
    this.subscriptions = [this.diagnostics];
    this.capabilities = {};
  }

  async start(workspaceFolders) {
    const child = spawn(this.program, ['lsp'], { stdio: ['pipe', 'pipe', 'pipe'] });
    this.process = child;
    child.on('error', (error) => {
      this.output.appendLine(`cannot start ${this.program}: ${error.message}`);
      this.ended(child);
      if (error.code === 'ENOENT') {
        this.missing();
      }
    });
    child.on('exit', (code) => {
      if (this.process === child) {
        this.output.appendLine(`graft lsp ended with ${code}`);
      }
      this.ended(child);
    });
    child.stdin.on('error', () => this.ended(child));
    child.stdout.on('data', (data) => this.receive(data));
    child.stderr.on('data', (data) => this.output.append(data.toString()));
    const answer = await this.request('initialize', {
      processId: process.pid,
      rootUri: workspaceFolders.length ? workspaceFolders[0].uri : null,
      workspaceFolders,
      capabilities: {},
    });
    this.capabilities = (answer && answer.capabilities) || {};
    this.notify('initialized', {});
    this.watch();
  }

  ended(child) {
    if (this.process !== child) {
      return;
    }
    this.process = undefined;
    for (const { resolve } of this.waiting.values()) {
      resolve(null);
    }
    this.waiting.clear();
    this.diagnostics.clear();
  }

  async stop() {
    this.subscriptions.forEach((s) => s.dispose());
    this.subscriptions = [];
    const child = this.process;
    if (!child) {
      return;
    }
    const stopped = new Promise((resolve) => child.once('exit', resolve));
    const limit = setTimeout(() => child.kill(), 2000);
    await this.request('shutdown', null);
    this.notify('exit', null);
    child.stdin.end();
    await stopped;
    clearTimeout(limit);
  }

  send(message) {
    if (!this.process) {
      return;
    }
    const body = JSON.stringify({ jsonrpc: '2.0', ...message });
    this.process.stdin.write(`Content-Length: ${Buffer.byteLength(body)}\r\n\r\n${body}`);
  }

  notify(method, params) {
    this.send({ method, params });
  }

  /** The result of a request; null when there is none, an error when it is refused. */
  request(method, params, token) {
    if (!this.process) {
      return Promise.resolve(null);
    }
    this.next += 1;
    const id = this.next;
    const answer = new Promise((resolve, reject) => this.waiting.set(id, { resolve, reject }));
    this.send({ id, method, params });
    if (token) {
      token.onCancellationRequested(() => this.notify('$/cancelRequest', { id }));
    }
    return answer;
  }

  receive(data) {
    this.buffer = Buffer.concat([this.buffer, data]);
    for (;;) {
      const head = this.buffer.indexOf('\r\n\r\n');
      if (head < 0) {
        return;
      }
      const found = /Content-Length: (\d+)/i.exec(this.buffer.slice(0, head).toString());
      const length = found ? Number(found[1]) : 0;
      const end = head + 4 + length;
      if (this.buffer.length < end) {
        return;
      }
      const body = this.buffer.slice(head + 4, end).toString('utf8');
      this.buffer = this.buffer.slice(end);
      try {
        this.handle(JSON.parse(body));
      } catch (error) {
        this.output.appendLine(`a message could not be handled: ${error.message}`);
      }
    }
  }

  handle(message) {
    if (message.method === 'textDocument/publishDiagnostics') {
      this.publish(message.params);
      return;
    }
    const waiting = this.waiting.get(message.id);
    if (!waiting) {
      return;
    }
    this.waiting.delete(message.id);
    const cancelled = -32800;
    if (message.error && message.error.code !== cancelled) {
      waiting.reject(new Error(message.error.message));
    } else {
      waiting.resolve(message.error ? null : message.result);
    }
  }

  publish({ uri, diagnostics }) {
    const found = diagnostics.map((d) => {
      const { start, end } = d.range;
      const diagnostic = new vscode.Diagnostic(
        new vscode.Range(start.line, start.character, end.line, end.character),
        d.message,
        vscode.DiagnosticSeverity.Error,
      );
      diagnostic.code = d.code;
      diagnostic.source = 'graft';
      return diagnostic;
    });
    this.diagnostics.set(vscode.Uri.parse(uri), found);
  }

  opened(document) {
    if (!isGraft(document)) {
      return;
    }
    this.notify('textDocument/didOpen', {
      textDocument: {
        uri: document.uri.toString(),
        languageId: 'graft',
        version: document.version,
        text: document.getText(),
      },
    });
  }

  /** Tells a server that was just started about the files that are open already. */
  reopen() {
    vscode.workspace.textDocuments.forEach((d) => this.opened(d));
  }

  watch() {
    const about = (document) => ({ textDocument: { uri: document.uri.toString() } });
    const watcher = vscode.workspace.createFileSystemWatcher('**/*.gft');
    const onDisk = () => this.notify('workspace/didChangeWatchedFiles', { changes: [] });
    this.subscriptions.push(
      watcher,
      watcher.onDidCreate(onDisk),
      watcher.onDidChange(onDisk),
      watcher.onDidDelete(onDisk),
      vscode.workspace.onDidOpenTextDocument((d) => this.opened(d)),
      vscode.workspace.onDidCloseTextDocument((d) => {
        if (isGraft(d)) {
          this.notify('textDocument/didClose', about(d));
        }
      }),
      vscode.workspace.onDidSaveTextDocument((d) => {
        if (isGraft(d)) {
          this.notify('textDocument/didSave', about(d));
        }
      }),
      vscode.workspace.onDidChangeTextDocument((event) => {
        const { document, contentChanges } = event;
        if (!isGraft(document) || !contentChanges.length) {
          return;
        }
        this.notify('textDocument/didChange', {
          textDocument: { uri: document.uri.toString(), version: document.version },
          contentChanges: contentChanges.map((c) => ({ range: range(c.range), text: c.text })),
        });
      }),
    );
  }
}

module.exports = { Server };
