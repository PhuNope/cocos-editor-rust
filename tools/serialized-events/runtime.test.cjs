const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { spawnSync } = require('node:child_process');
const os = require('node:os');
const root = path.resolve(__dirname, '..', '..');
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'cocos-ev1-'));
const ts = process.env.COCOS_EVENT_TSC || path.join(root, 'tools', 'semantic-index', 'node_modules', 'typescript', 'bin', 'tsc');
for (const [from, to] of [
    [path.join(root, 'cocos-shared', 'engine-features', 'SerializableEvent.ts'), 'SerializableEvent.ts'],
    [path.join(__dirname, 'typecheck.ts'), 'typecheck.ts'],
]) {
    const source = fs.existsSync(from) ? from : path.join(root, 'engine-features', 'SerializableEvent.ts');
    fs.copyFileSync(source, path.join(tmp,to));
}
const result = spawnSync(process.execPath, [ts, '--strict', '--target', 'ES2015', '--module', 'commonjs', '--declaration', 'SerializableEvent.ts', 'typecheck.ts'], { cwd: tmp, encoding: 'utf8' });
assert.equal(result.status, 0, (result.stdout || '') + (result.stderr || '') + String(result.error || ''));
const { SerializableEvent, validateEventDocument } = require(path.join(tmp, 'SerializableEvent.js'));
test.after(() => fs.rmSync(tmp, { recursive: true, force: true }));
const golden = () => JSON.parse(fs.readFileSync(path.join(__dirname, 'golden.json'), 'utf8'));

test('typed compiler gate and canonical shared event document', () => {
    const raw = golden();
    const doc = validateEventDocument(raw);
    assert.deepEqual(doc.bindings[0].arguments.map(a => a.parameterId), ['message','first','second','flag']);
    assert.deepEqual(validateEventDocument(JSON.parse(JSON.stringify(doc))), doc);
    assert.equal(Object.isFrozen(doc.bindings[0].method.parameters), true);
    raw.bindings[0].arguments[0].eventParameterId = 'changed';
    assert.equal(doc.bindings[0].arguments[2].eventParameterId, 'amount');
});

test('exact shape, strict scalar mapping, bounded identity and list admission', () => {
    for (const mutate of [
        d => d.declaration.version = 2,
        d => d.declaration.eventId = 'bad id',
        d => d.bindings[0].arguments[0].eventParameterId = 'isCritical',
        d => d.bindings[0].arguments[1].value = 1,
        d => d.bindings[1].target.id = 'wrong',
        d => d.bindings[1].listenerId = 'a1',
        d => d.bindings[0].arguments[2].parameterId = 'second',
        d => d.bindings[0].target.kind = 'node',
        d => d.bindings[0].unexpected = 'unknown',
        d => d.bindings[0].method.parameters[1].id = 'message',
        d => d.declaration.parameters.push({id:'x', type:'string'}, {id:'y', type:'boolean'}),
        d => d.bindings = new Array(65).fill(d.bindings[0]),
        d => d.bindings[0].arguments[0] = { parameterId:'second', source:'constant', value:Infinity },
        d => d.bindings[0].arguments[2] = { parameterId:'message', source:'constant', value:'😀'.repeat(1025) },
        d => d.bindings[0].arguments[2] = { parameterId:'message', source:'constant', value:'\ud800' },
        d => d.bindings[0].arguments[0].evil = true,
        d => delete d.bindings[0].arguments[0],
    ]) {
        const raw = golden(); mutate(raw);
        assert.throws(() => validateEventDocument(raw), /SerializableEvent/);
    }
    let accessed = 0;
    const raw = golden();
    Object.defineProperty(raw.bindings[0], 'listenerId', {get(){accessed++;throw new Error('getter')}});
    assert.throws(() => validateEventDocument(raw), /SerializableEvent/);
    assert.equal(accessed, 0);
});

test('explicit exact target and method passed to resolver; dynamic reorder/repeat; runtime after persistent', () => {
    const calls = [], notices = [];
    const event = new SerializableEvent(n => notices.push(n));
    const raw = golden();
    event.configure(raw, (target, method) => {
        assert.deepEqual(target, {kind:'component', id:'scene/component-2'});
        assert.equal(method.id, 'project/m1');
        assert.equal(method.signatureId, 'v1');
        return (...args) => calls.push(['persistent', ...args]);
    });
    event.subscribe((...args) => calls.push(['runtime', ...args]));
    assert.equal(calls.length, 0); // configuration is data only
    event.invoke(12,false,'test');
    assert.deepEqual(calls, [['persistent','test',12,12,true],['runtime',12,false,'test']]);
    assert.deepEqual(notices, []);
    event.invoke('12',false,'test');
    assert.equal(calls.length, 2);
    assert.equal(notices[0].kind, 'arguments');
    const snapshot = event.persistentDocument;
    assert.throws(() => event.configure({...raw,bindings:[raw.bindings[0],raw.bindings[0]]}, () => {}));
    assert.equal(event.persistentDocument, snapshot);
});

test('missing/failed listeners isolated and diagnostics bounded even throwing', () => {
    const raw = golden();
    const original = raw.bindings[0];
    raw.bindings = Array.from({length: 64}, (_, i) => ({...original,listenerId:'row'+i,target:{kind:'component',id:'target'+i}}));
    let notices = 0, count = 0;
    const event = new SerializableEvent(() => { notices++; throw Error(); });
    event.configure(raw, target => {
        if (target.id === 'target0') throw Error();
        if (target.id === 'target1') return () => { throw Error(); };
        if (target.id === 'target63') return () => count++;
        return undefined;
    });
    event.subscribe(() => { throw Error(); });
    event.subscribe(() => count++);
    event.invoke(1,false,'valid');
    assert.equal(count, 2);
    assert.equal(notices, 16);
    event.invoke(2,false,'valid');
    assert.equal(count, 4);
    assert.equal(notices, 32);
});

test('mutations are next invocation; once consumed before nested dispatch', () => {
    const event = new SerializableEvent();
    let first = true, b;
    const order = [];
    event.subscribe(() => {
        order.push('a');
        if (first) {
            first = false;
            b.dispose();
            event.subscribe(() => order.push('c'));
            event.invoke();
        }
    });
    b = event.subscribe(() => order.push('b'));
    const once = event.once(() => { order.push('once'); event.invoke(); });
    event.invoke();
    // nested invocation consumes once before its own nested invocation.
    assert.deepEqual(order, ['a','a','once','a','c','c','b']);
    assert.equal(b.active,false);
    assert.equal(once.active,false);
    event.invoke();
    assert.deepEqual(order.slice(-2),['a','c']);
});

test('duplicate subscription identity, unsubscribe, disabled state and immediate owner teardown', () => {
    const event = new SerializableEvent();
    let calls = 0;
    const fn = () => calls++;
    const a = event.subscribe(fn), b = event.subscribe(fn);
    a.dispose(); a.dispose(); event.invoke();
    assert.equal(calls,1);
    event.unsubscribe(fn); assert.equal(b.active,false);
    event.once(() => event.dispose());
    const later = event.subscribe(fn);
    event.enabled = false; event.invoke(); assert.equal(later.active,true);
    event.enabled = true; event.invoke(); assert.equal(later.active,false);
    event.invoke(); assert.equal(calls,1);
    assert.throws(() => event.subscribe(fn));
    assert.throws(() => event.configure(golden(), () => {}));
});

test('reentrancy is bounded; invalid-input diagnostics cannot recursively overflow', () => {
    let count = 0;
    const notices = [];
    const event = new SerializableEvent(n => notices.push(n));
    event.subscribe(() => { count++; event.invoke(); });
    event.invoke();
    assert.equal(count,32);
    assert.deepEqual(notices.map(n => n.kind),['depth']);
    let invalid = 0;
    const recursive = new SerializableEvent(() => { invalid++; recursive.invoke(); });
    recursive.configure(golden(), () => {});
    recursive.invoke();
    assert.equal(invalid,1);
    const many = new SerializableEvent();
    for(let i=0;i<256;i++) many.subscribe(() => {});
    assert.throws(() => many.once(() => {}),/budget/);
});

test('persistent replacement during dispatch affects only next invocation; no serialization of subscribers', () => {
    const raw = golden();
    raw.bindings[1].enabled = true;
    const event = new SerializableEvent();
    const order = [];
    event.configure(raw, (target) => () => {
        order.push(target.kind);
        if (target.kind === 'component') event.configure({...raw,bindings:[]}, () => {});
    });
    const sub = event.subscribe(() => order.push('runtime'));
    event.invoke(3,true,'x');
    assert.deepEqual(order,['component','static','runtime']);
    assert.equal(event.persistentDocument.bindings.length,0);
    event.invoke(3,true,'x');
    assert.equal(order.at(-1),'runtime');
    const wire = JSON.stringify(event.persistentDocument);
    assert.equal(wire.includes('runtime'),false);
    assert.equal(sub.active,true);
    event.dispose(); assert.equal(sub.active,false);
});
