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
