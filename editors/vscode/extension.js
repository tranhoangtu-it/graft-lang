// Graft in VS Code. The language itself is served by `graft lsp`; this starts it and hands
// its answers to the editor, and runs and tests programs in a terminal.
'use strict';

const vscode = require('vscode');
const fs = require('fs');
const path = require('path');
const { execFile } = require('child_process');
const { Server } = require('./server');
const { register } = require('./features');

let server;
let output;

const graftPath = () => vscode.workspace.getConfiguration('graft').get('path') || 'graft';

const isGraft = (document) => document.languageId === 'graft';

async function notFound(program) {
  const settings = 'Open settings';
  const chosen = await vscode.window.showErrorMessage(
    `Graft was not found: there is no program \`${program}\`. Install graft and put it on the PATH, or set "graft.path" to the whole path of it.`,
    settings,
  );
  if (chosen === settings) {
    await vscode.commands.executeCommand('workbench.action.openSettings', 'graft.path');
  }
}

/** Whether `graft` can be started, after saying so if it cannot. */
function found() {
  const program = graftPath();
  return new Promise((resolve) => {
    execFile(program, ['--version'], (error) => {
      if (error) {
        notFound(program);
      }
      resolve(!error);
    });
  });
}

/** The outermost folder with a `main.gft` around a file, as the compiler takes it. */
function projectOf(file) {
  const open = vscode.workspace.getWorkspaceFolder(vscode.Uri.file(file));
  const limit = open ? open.uri.fsPath : path.parse(file).root;
  let project = file;
  let folder = path.dirname(file);
  for (let level = 0; level < 12; level += 1) {
    if (fs.existsSync(path.join(folder, 'main.gft'))) {
      project = folder;
    }
    const parent = path.dirname(folder);
    if (path.relative(limit, folder) === '' || parent === folder) {
      break;
    }
    folder = parent;
  }
  return project;
}

async function command(name, args) {
  const editor = vscode.window.activeTextEditor;
  if (!editor || !isGraft(editor.document) || editor.document.isUntitled) {
    vscode.window.showInformationMessage('Open a saved .gft file first.');
    return;
  }
  if (!(await found())) {
    return;
  }
  for (const document of vscode.workspace.textDocuments) {
    if (isGraft(document) && document.isDirty && !document.isUntitled) {
      await document.save();
    }
  }
  const project = projectOf(editor.document.uri.fsPath);
  const folder = fs.statSync(project).isDirectory() ? project : path.dirname(project);
  const task = new vscode.Task(
    { type: 'graft', command: name },
    vscode.workspace.getWorkspaceFolder(editor.document.uri) || vscode.TaskScope.Workspace,
    `${name} ${path.basename(project)}`,
    'graft',
    new vscode.ProcessExecution(graftPath(), [...args, project], { cwd: folder }),
  );
  task.presentationOptions = { clear: true, focus: name !== 'test' };
  // A program that is running with hot reload would hold on to the terminal.
  for (const running of vscode.tasks.taskExecutions) {
    if (running.task.name === task.name && running.task.source === 'graft') {
      running.terminate();
    }
  }
  await vscode.tasks.executeTask(task);
}

async function start() {
  const program = graftPath();
  server = new Server(program, output, () => notFound(program));
  const folders = (vscode.workspace.workspaceFolders || []).map((f) => ({
    uri: f.uri.toString(),
    name: f.name,
  }));
  await server.start(folders);
  return server;
}

async function restart() {
  if (server) {
    await server.stop();
  }
  await start();
  server.reopen();
}

async function activate(context) {
  output = vscode.window.createOutputChannel('Graft');
  context.subscriptions.push(output);
  const running = () => server;
  register(context, running);
  context.subscriptions.push(
    vscode.commands.registerCommand('graft.run', () => command('run', ['run'])),
    vscode.commands.registerCommand('graft.runHot', () => command('run with hot reload', ['run', '--hot'])),
    vscode.commands.registerCommand('graft.test', () => command('test', ['test'])),
    vscode.commands.registerCommand('graft.restart', restart),
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (event.affectsConfiguration('graft.path')) {
        restart().catch((error) => output.appendLine(String(error)));
      }
    }),
  );
  try {
    await start();
    server.reopen();
  } catch (error) {
    output.appendLine(String(error));
  }
  // For the test of the extension.
  return { running };
}

function deactivate() {
  return server ? server.stop() : undefined;
}

module.exports = { activate, deactivate };
