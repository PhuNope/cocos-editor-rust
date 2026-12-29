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
