import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const manifest=JSON.parse(readFileSync(new URL('../data/builtin/package.json',import.meta.url),'utf8'));
test('Scene Documents opens through the existing extension menu route',()=>{
 const item=manifest.contributions.menu.find(m=>m.path==='File'&&m.label==='Scene Documents...');
 assert.deepEqual(item?.args,{panel:'scene-documents'});
 assert.equal(item?.message,'open-panel');
 const source=readFileSync(new URL('../src/presentation/core_extension.rs',import.meta.url),'utf8');
 assert.match(source,/register_panel\("scene-documents"/);
});
test('GD2b menu actions and shortcuts remain unique and use the registered routes',()=>{
 const menus=manifest.contributions.menu, keys=manifest.contributions.shortcuts;
 for(const [message,key] of [['load-empty-scene','ctrl+n'],['save-all-scenes','ctrl+alt+s'],['close-active-scene','ctrl+w'],['reopen-closed-scene','ctrl+shift+t']]){
  assert.equal(menus.filter(m=>m.message===message).length,1,message);
  assert.equal(keys.filter(k=>k.message===message&&k.win===key).length,1);
  assert.equal(keys.filter(k=>k.win===key).length,1);
 }
 assert.equal(menus.filter(m=>m.message==='close-other-scenes').length,1);
});
test('Scene Safety is a registered File panel, with scene conflict/recovery commands',()=>{
 const item=manifest.contributions.menu.find(m=>m.path==='File'&&m.label==='Scene Safety...');
 assert.deepEqual(item?.args,{panel:'scene-safety'});
 assert.equal(item?.message,'open-panel');
 const core=readFileSync(new URL('../src/presentation/core_extension.rs',import.meta.url),'utf8');
 const routes=readFileSync(new URL('../src/application/messages.rs',import.meta.url),'utf8');
 assert.match(core,/register_panel\("scene-safety"/);
 for(const m of ['check-scene-files','save-scene-document-copy','reload-scene-document','capture-scene-recovery','restore-scene-recovery','delete-scene-recovery']){
  assert.ok(routes.includes('"'+m+'"'),m);
 }
});
