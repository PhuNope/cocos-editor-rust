import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const manifest=JSON.parse(readFileSync(new URL('../data/builtin/package.json',import.meta.url),'utf8'));
const menus=manifest.contributions.menu;
const keys=manifest.contributions.shortcuts;
test('palette and quick open are normal menu routes and have unique shortcuts without changing Play',()=>{
 for (const [message,win] of [['command-palette','ctrl+shift+p'],['quick-open','ctrl+o']]) {
  assert.equal(menus.filter(x=>x.message===message).length,1,message);
  assert.equal(keys.filter(x=>x.message===message && x.win===win).length,1,message);
  assert.equal(keys.filter(x=>x.win===win).length,1,win);
 }
 assert.ok(keys.some(x=>x.message==='preview' && x.win==='ctrl+p'));
});
test('creation palettes have distinct routes and rebindable shortcuts',()=>{
 for (const [message,win] of [['create-node-palette','ctrl+shift+n'],['add-component-palette','ctrl+shift+a']]) {
  assert.equal(menus.filter(x=>x.message===message).length,1,message);
  assert.equal(keys.filter(x=>x.message===message && x.win===win).length,1,message);
  assert.equal(keys.filter(x=>x.win===win).length,1,win);
 }
});
test('workspace controls are data-driven and focus shortcut does not collide',()=>{
 for (const message of ['workspace-scene','workspace-game','workspace-restore','toggle-scene-focus']) {
  assert.equal(menus.filter(x=>x.message===message).length,1,message);
 }
 assert.equal(keys.filter(x=>x.message==='toggle-scene-focus' && x.win==='ctrl+shift+f').length,1);
 assert.equal(keys.filter(x=>x.win==='ctrl+shift+f').length,1);
 const layouts=JSON.parse(readFileSync(new URL('../data/workspaces.json',import.meta.url),'utf8'));
 const ids=node=>[...(node.panels??[]),...(node.children??[]).flatMap(ids)];
 for(const [name,layout] of Object.entries(layouts)) {
  assert.equal(new Set(ids(layout)).size,ids(layout).length,name);
  assert.ok(ids(layout).includes('scene') && ids(layout).includes('game'),name);
 }
 assert.equal(Object.keys(layouts).length,2);
});
