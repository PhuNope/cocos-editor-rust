'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const ts = require('typescript');
const { lowerComponentQueries } = require('./component-query.cjs');
const A = 'if_11111111-1111-4111-8111-111111111111';
const B = 'if_22222222-2222-4222-8222-222222222222';
const engine = `declare module 'cc' {
    export class Component { node: Node; }
    export class Node {
        getComponent<T>(ctor: new () => T): T | null;
        getComponent<T>(): T | null;
        getComponents<T>(): T[];
        getComponentInChildren<T>(): T | null;
        getComponentsInChildren<T>(includeInactive?: boolean): T[];
    }
    export function getComponentByInterface<T>(node: Node, id: string): T | null;
    export function getComponentsInChildrenByInterface<T>(node: Node, id: string, inactive?: boolean): T[];
}`;
function fixture(t, source, extra = {}) {
    const root = fs.mkdtempSync(path.join(os.tmpdir(), 'cocos-query-'));
    t.after(() => fs.rmSync(root, { recursive:true, force:true }));
    const files = {'types/cc.d.ts':engine,'assets/main.ts':source,...extra};
    for (const [id,text] of Object.entries(files)) {
        const file = path.join(root,id);
        fs.mkdirSync(path.dirname(file),{recursive:true}); fs.writeFileSync(file,text);
    }
    const make = () => ts.createProgram(Object.keys(files).map(id=>path.join(root,id)), {
        strict:true, noEmit:true, types:[], target:ts.ScriptTarget.ES2020,
        module:ts.ModuleKind.Preserve,moduleResolution:ts.ModuleResolutionKind.Bundler,verbatimModuleSyntax:true,
    });
    const check = program => assert.deepEqual(ts.getPreEmitDiagnostics(program).map(d=>ts.flattenDiagnosticMessageText(d.messageText,'\n')),[]);
    const program = make(); check(program);
    return {root,program,make,check};
}
test('class alias becomes runtime argument, native and unrelated methods stay unchanged', t => {
    const {root,program,make,check}=fixture(t, `import { Node } from 'cc'; import { Enemy as Renamed } from './enemy';
        declare const n: Node;
        class Other { getComponent<T>(): T | null { return null; } }
        export const a = n.getComponent<Renamed>();
        export const b = n.getComponent<Renamed>(Renamed);
        export const c = new Other().getComponent<Renamed>();`, {'assets/enemy.ts':`import {Component} from 'cc'; export class Enemy extends Component {}`});
    const result=lowerComponentQueries(ts,program,root);
    assert.equal(result.classQueries,1); assert.equal(result.interfaceQueries,0);
    assert.equal(result.files.length,1);
    assert.match(result.files[0].source,/a = n\.getComponent<Renamed>\(Renamed\)/);
    assert.match(result.files[0].source,/b = n\.getComponent<Renamed>\(Renamed\)/);
    assert.match(result.files[0].source,/new Other\(\)\.getComponent<Renamed>\(\)/);
    fs.writeFileSync(path.join(root,result.files[0].id),result.files[0].source); check(make());
});
test('same-name interfaces use distinct persistent IDs, receiver evaluated once and boolean preserved', t => {
    const {root,program,make,check}=fixture(t, `import { Node } from 'cc'; import type { IAttack as A } from './a'; import type { IAttack as B } from './b';
        declare function receiver(): Node;
        const __cocos_getComponentByInterface = 0;
        export const a = receiver().getComponent<A>();
        export const b = receiver().getComponentsInChildren<B>(true);`, {'assets/a.ts':'export interface IAttack { a: number }','assets/b.ts':'export interface IAttack { b: string }'});
    const result=lowerComponentQueries(ts,program,root,{'assets/a.ts#IAttack':A,'assets/b.ts#IAttack':B});
    assert.throws(()=>lowerComponentQueries(ts,program,root,{'assets/a.ts#IAttack':A,'assets/b.ts#IAttack':A}),/duplicate persistent interface ID/);
    assert.deepEqual(result.requiredInterfaceIds,[A,B]); assert.equal(result.interfaceQueries,2);
    const source=result.files[0].source;
    assert.match(source,new RegExp('getComponentByInterface as __cocos_getComponentByInterface_\\d+'));
    assert.ok(source.includes('receiver(), "'+A+'"')); assert.ok(source.includes('receiver(), "'+B+'", true'));
    assert.equal((source.match(/receiver\(\)/g)||[]).length,3); // declaration plus two calls
    fs.writeFileSync(path.join(root,result.files[0].id),source); check(make());
});
test('fails rather than erase a type-only class, missing ID or optional query', t => {
    const fixtures = [
        [`import {Node} from 'cc'; import type {Enemy} from './enemy'; declare const n:Node; n.getComponent<Enemy>();`,/runtime value import/,{'assets/enemy.ts':`import {Component} from 'cc'; export class Enemy extends Component {}`}],
        [`import {Node} from 'cc'; interface IAttack { a:number } declare const n:Node; n.getComponent<IAttack>();`,/Missing persistent interface ID/,{}],
        [`import {Node} from 'cc'; interface IAttack { a:number } declare const n:Node | undefined; n?.getComponent<IAttack>();`,/Optional ComponentQuery/,{}],
    ];
    for(const [source,error,extra] of fixtures) {const {root,program}=fixture(t,source,extra); assert.throws(()=>lowerComponentQueries(ts,program,root),error);}
});
