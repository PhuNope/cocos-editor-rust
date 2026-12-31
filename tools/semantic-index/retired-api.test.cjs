'use strict';
const test=require('node:test'),assert=require('node:assert/strict'),ts=require('typescript');
const {assertNoRetiredEngineApi}=require('./retired-api.cjs');
const ast=s=>ts.createSourceFile('assets/Main.ts',s,ts.ScriptTarget.Latest,true);
test('EV8 rejects retired engine imports, alias access, namespace and CommonJS without executing source',()=>{
 for(const s of [
  "import {EventHandler as EH} from 'cc';",
  "import {Component as C} from 'cc'; new C.EventHandler();",
  "import * as cx from 'cc'; cx['EventHandler'];",
  "import * as cx from 'cc'; cx.Component.EventHandler;",
  "const {EventHandler:E}=require('cc');",
  "const cx=require('cc'); cx.EventHandler;",
  "export {EventHandler} from 'cc';"
 ])assert.throws(()=>assertNoRetiredEngineApi(ts,ast(s)),/EV8 retired/);
 assert.doesNotThrow(()=>assertNoRetiredEngineApi(ts,ast("class EventHandler{}; const x={EventHandler:1}; x.EventHandler;")));
 assert.doesNotThrow(()=>assertNoRetiredEngineApi(ts,ast("import {SerializableEvent,Component} from 'cc'; const click=new SerializableEvent();")));
});
