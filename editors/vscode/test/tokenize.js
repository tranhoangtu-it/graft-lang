// node tokenize.js <grammar> <files..>: runs a TextMate grammar over files with the regular
// expressions of JavaScript, which cover all the grammar uses, and needs no packages.
// Writes JSON: for each file its spans [start, end, scopes] in bytes, and how many rules
// are still open at its end.
'use strict';

const fs = require('fs');

const [grammarPath, ...files] = process.argv.slice(2);
const grammar = JSON.parse(fs.readFileSync(grammarPath, 'utf8'));

/** The rules a list of patterns stands for. */
function rules(patterns, seen = new Set()) {
  return (patterns || []).flatMap((p) => {
    if (p.include) {
      const name = p.include.slice(1);
      const rule = grammar.repository[name];
      if (!rule) {
        throw new Error(`there is no rule ${p.include}`);
      }
      if (rule.match || rule.begin) {
        return [rule];
      }
      if (seen.has(name)) {
        return [];
      }
      return rules(rule.patterns, new Set(seen).add(name));
    }
    return [p];
  });
}

const compiled = new Map();
function search(source, line, from) {
  if (!compiled.has(source)) {
    compiled.set(source, new RegExp(source, 'g'));
  }
  const expression = compiled.get(source);
  expression.lastIndex = from;
  return expression.exec(line);
}

const quoted = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

function tokenize(text) {
  const spans = [];
  const stack = [];
  let offset = 0;
  for (const line of text.split('\n')) {
    const bytes = (i) => offset + Buffer.byteLength(line.slice(0, i));
    let at = 0;
    const note = (end, extra) => {
      const scopes = stack.map((s) => s.name).concat(extra || []).filter(Boolean);
      if (end > at) {
        spans.push([bytes(at), bytes(end), scopes.join(' ')]);
      }
      at = end;
    };
    let steps = 0;
    while (at <= line.length && steps < 10000) {
      steps += 1;
      const top = stack[stack.length - 1];
      let best;
      const end = top && search(top.end, line, at);
      if (end) {
        best = { found: end };
      }
      for (const rule of rules(top ? top.rule.patterns : grammar.patterns)) {
        const found = search(rule.match || rule.begin, line, at);
        if (found && (!best || found.index < best.found.index)) {
          best = { found, rule };
        }
      }
      if (!best) {
        note(line.length);
        break;
      }
      const { found, rule } = best;
      const stop = found.index + found[0].length;
      note(found.index);
      if (!rule) {
        note(stop);
        stack.pop();
      } else if (rule.begin) {
        const closes = rule.end.replace(/\\(\d)/g, (_, n) => quoted(found[Number(n)] || ''));
        stack.push({ rule, name: rule.name, end: closes });
        note(stop);
      } else {
        const captures = Object.values(rule.captures || {}).map((c) => c.name);
        note(stop, [rule.name, ...captures]);
        if (stop === found.index) {
          break;
        }
      }
    }
    if (steps >= 10000) {
      throw new Error(`the grammar goes round in circles at: ${line}`);
    }
    offset += Buffer.byteLength(line) + 1;
  }
  return { spans, open: stack.length };
}

const result = files.map((f) => tokenize(fs.readFileSync(f, 'utf8')));
process.stdout.write(JSON.stringify(result));
