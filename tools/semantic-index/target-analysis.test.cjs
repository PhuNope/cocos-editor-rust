'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const ts = require('typescript');
const { analyzeWebTarget } = require('./target-analysis.cjs');
const { observeInputs } = require('./fingerprint.cjs');

function fixture(t) {
    const root = fs.mkdtempSync(path.join(os.tmpdir(),'cocos-target-'));
    t.after(()=>fs.rmSync(root,{recursive:true,force:true}));
    const write = (id,source)=>{const file=path.join(root,id);fs.mkdirSync(path.dirname(file),{recursive:true});fs.writeFileSync(file,source);};
    write('types/cc.d.ts',[
        "declare module 'cc' {",
        'export class Component {}',
        'export namespace _decorator { function ccclass(id: string): ClassDecorator; }',
        '}',
    ].join('\n'));
    write('assets/main.ts',[
        "import {Component,_decorator} from 'cc';",
        'export interface IAttack { attack(): void; }',
        '// #if DEBUG',
        "@_decorator.ccclass('DebugEnemy') export class DebugEnemy extends Component implements IAttack { attack(){} }",
        '// #else',
        "@_decorator.ccclass('Enemy') export class Enemy extends Component implements IAttack { attack(){} }",
        '// #endif',
        '// #if EDITOR',
        'import "node:fs";',
        '// #endif',
    ].join('\n'));
    write('assets/Editor/Tool.ts','import "node:fs";');
    write('assets/unused.ts','const n: number = "not reachable";');
    return {root,write,options:{declarations:['types/cc.d.ts']}};
}
test('target metadata follows prepared checked graph and retains interface IDs across defines',t=>{
    const {root,options}=fixture(t);
    const debug=analyzeWebTarget(ts,root,['assets/main.ts'],{},{...options,defines:['DEBUG']});
    assert.deepEqual(debug.index.classes.map(c=>c.classId),['DebugEnemy']);
    const release=analyzeWebTarget(ts,root,['assets/main.ts'],debug.index.ids,options);
    assert.deepEqual(release.index.classes.map(c=>c.classId),['Enemy']);
    assert.deepEqual(release.index.ids,debug.index.ids);
    assert.deepEqual(release.index.classes[0].interfaces,[debug.index.ids['assets/main.ts#IAttack']]);
    assert.equal(release.index.bindingReady,true);
    assert.deepEqual(release.graph.modules.map(m=>m.id),['assets/main.ts']);
    assert.ok(!fs.existsSync(path.join(root,'temp')));
});
test('type-only decorated modules require explicit runtime inclusion',t=>{
    const {root,write,options}=fixture(t);
    write('assets/main.ts','import type { Enemy } from "./enemy"; export type T = Enemy;');
    write('assets/enemy.ts',"import {Component,_decorator} from 'cc'; @_decorator.ccclass('Enemy') export class Enemy extends Component {}");
    assert.throws(()=>analyzeWebTarget(ts,root,['assets/main.ts'],{},options),/requires a runtime entry or import/);
    const result=analyzeWebTarget(ts,root,['assets/main.ts','assets/enemy.ts'],{},options);
    assert.deepEqual(result.index.classes.map(c=>c.classId),['Enemy']);
    assert.throws(()=>analyzeWebTarget(ts,root,['assets/Editor/Tool.ts'],{},options),/Unsupported bootstrap class module/);
});
test('observer covers original source reads through target preparation and rejects mutation',t=>{
    const {root,write,options}=fixture(t);
    const observer=observeInputs(ts,ts.sys);
    const target=analyzeWebTarget(ts,root,['assets/main.ts'],{},options,observer.sys);
    assert.match(observer.finish({ids:target.index.ids}),/^[0-9a-f]{64}$/);
    write('assets/main.ts','export const changed = 1;');
    assert.throws(()=>observer.finish({ids:target.index.ids}),/inputs changed/);
});
test('EV8 actual checked target rejects old Cocos declarations/import even if TypeChecker accepts the old API',t=>{
    const {root,write,options}=fixture(t);
    write('types/cc.d.ts',"declare module 'cc' { export class Component {} export class EventHandler {} export namespace _decorator { function ccclass(id:string):ClassDecorator; } }");
    write('assets/main.ts',"import {EventHandler as EH} from 'cc'; export const value=new EH();");
    assert.throws(()=>analyzeWebTarget(ts,root,['assets/main.ts'],{},options),/EV8 retired Cocos callback API/);
    write('assets/main.ts',"class EventHandler {} export const value=new EventHandler();");
    assert.doesNotThrow(()=>analyzeWebTarget(ts,root,['assets/main.ts'],{},options));
});
