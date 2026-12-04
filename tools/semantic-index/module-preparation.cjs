'use strict';
const path = require('node:path');
const IDENTIFIER = /^[A-Za-z_][A-Za-z0-9_]*$/;
const DIRECTIVE = /^\s*(?:\/\/\s*)?#(if|elif|else|endif)\b(.*)$/;
const MAX_SOURCE_BYTES = 32 * 1024 * 1024;

function webDefines(extra = []) {
    if (!Array.isArray(extra) || extra.length > 256) throw Error('Expected an array of build defines');
    const defines = new Set(['BUILD', 'WEB']);
    for (const name of extra) {
        if (typeof name !== 'string' || name.length > 128 || !IDENTIFIER.test(name) || name === 'true' || name === 'false')
            throw Error('Invalid build define: ' + name);
        if (name !== 'EDITOR') defines.add(name);
    }
    return defines;
}

// Small bounded expression grammar: !, &&, ||, parentheses and identifiers.
// Parse both operands even if the logical result is already known.
function evaluate(expression, defines) {
    if (expression.length > 4096) throw Error('Conditional expression too long');
    const tokens = [];
    const scanner = /\s*(\|\||&&|!|\(|\)|[A-Za-z_][A-Za-z0-9_]*)/y;
    while (scanner.lastIndex < expression.length) {
        const at = scanner.lastIndex;
        if (!expression.slice(at).trim()) break;
        const match = scanner.exec(expression);
        if (!match) throw Error('Invalid conditional expression near: ' + expression.slice(at));
        tokens.push(match[1]);
        if (tokens.length > 256) throw Error('Too many conditional tokens');
    }
    let index = 0;
    function unary() {
        const token = tokens[index++];
        if (token === '!') return !unary();
        if (token === '(') {
            const value = or();
            if (tokens[index++] !== ')') throw Error('Expected closing parenthesis');
            return value;
        }
        if (!token || !IDENTIFIER.test(token)) throw Error('Expected conditional identifier');
        return token === 'true' || (token !== 'false' && token !== 'EDITOR' && defines.has(token));
    }
    function and() {
        let value = unary();
        while (tokens[index] === '&&') { ++index; const rhs = unary(); value = value && rhs; }
        return value;
    }
    function or() {
        let value = and();
        while (tokens[index] === '||') { ++index; const rhs = and(); value = value || rhs; }
        return value;
    }
    const value = or();
    if (index !== tokens.length) throw Error('Unexpected conditional token: ' + tokens[index]);
    return value;
}

// Whole-line directives are reserved even inside multiline literals/comments.
// Preserve UTF-16 offsets and original line endings by masking removed text.
function prepareSource(file, source, defines) {
    const lines = source.split(/(\r\n|\n|\r)/);
    const stack = [];
    let removedLines = 0;
    for (let i = 0; i < lines.length; i += 2) {
        const active = stack.at(-1)?.active ?? true;
        const match = DIRECTIVE.exec(lines[i]);
        if (match) {
            const [, command, expression] = match;
            try {
                if (command === 'if') {
                    if (stack.length >= 128) throw Error('Conditional nesting limit exceeded');
                    const condition = evaluate(expression, defines);
                    stack.push({ parent: active, active: active && condition, taken: condition, elseSeen: false });
                } else {
                    const frame = stack.at(-1);
                    if (!frame) throw Error('#' + command + ' without #if');
                    if (command === 'elif') {
                        if (frame.elseSeen) throw Error('#elif after #else');
                        const condition = evaluate(expression, defines);
                        frame.active = frame.parent && !frame.taken && condition;
                        frame.taken ||= condition;
                    } else {
                        if (expression.trim()) throw Error('Unexpected expression after #' + command);
                        if (command === 'else') {
                            if (frame.elseSeen) throw Error('Duplicate #else');
                            frame.elseSeen = true;
                            frame.active = frame.parent && !frame.taken;
                            frame.taken = true;
                        } else stack.pop();
                    }
                }
            } catch (error) { throw Error(file + ':' + (i / 2 + 1) + ': ' + error.message); }
        }
        if (match || !active) {
            ++removedLines;
            lines[i] = lines[i].replace(/[^\t ]/g, ' ');
        }
    }
    if (stack.length) throw Error(file + ': Unclosed #if');
    return { source: lines.join(''), removedLines };
}

// A build-local read overlay prepares authored asset scripts once. Both graph
// and compiler use it, including additional type-only source reads. Packages,
// declarations and configuration files are left untouched.
function createPreparedWebSystem(root, extra, system) {
    const defines = webDefines(extra);
    const canonical = file => path.resolve(system.realpath ? system.realpath(file) : file);
    root = canonical(root);
    const cache = new Map();
    let bytes = 0;
    const sys = { ...system, readFile(file, ...args) {
        const id = path.relative(root, canonical(file)).split(path.sep).join('/');
        if (!id.startsWith('assets/') || id.split('/').includes('node_modules') ||
            !/\.[cm]?[jt]s$/i.test(id) || /\.d\.[cm]?ts$/i.test(id)) return system.readFile(file, ...args);
        if (cache.has(id)) return cache.get(id).source;
        const source = system.readFile(file, ...args);
        if (source === undefined) return undefined;
        bytes += Buffer.byteLength(source);
        if (bytes > MAX_SOURCE_BYTES || cache.size >= 2048) throw Error('Prepared source limit exceeded');
        const prepared = prepareSource(id, source, defines);
        cache.set(id, prepared);
        return prepared.source;
    } };
    return { sys, summary() {
        return { profile: 'web-conditional-v1', defines: [...defines].sort(),
            preparedFiles: cache.size, removedLines: [...cache.values()].reduce((sum, file) => sum + file.removedLines, 0) };
    } };
}
module.exports = { webDefines, prepareSource, createPreparedWebSystem };
