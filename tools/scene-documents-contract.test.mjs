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
test('Prefab stage close and reference composition use explicit message routes',()=>{
 const routes=readFileSync(new URL('../src/application/messages.rs',import.meta.url),'utf8');
 const shell=readFileSync(new URL('../src/presentation/scene_tabs.rs',import.meta.url),'utf8');
 const graph=readFileSync(new URL('../src/application/context/prefab_edit.rs',import.meta.url),'utf8');
 for(const m of ['exit-prefab-edit','resolve-prefab-close','set-scene-reference']){
  assert.ok(routes.includes('"'+m+'"'),m);
  assert.ok(shell.includes('"'+m+'"'),m);
 }
 assert.match(routes,/r\.on\("exit-prefab-edit"[^\n]*request_close_prefab/);
 assert.match(graph,/write_text_checked/);
 for(const text of ['Save & Exit','Discard & Exit','Cancel','Pin as Scene Reference'])assert.ok(shell.includes(text),text);
});
test('GD3a node editor flags are routed with stage epoch and kept outside scene serialization',()=>{
 const routes=readFileSync(new URL('../src/application/messages.rs',import.meta.url),'utf8');
 const state=readFileSync(new URL('../src/application/context/editor_node_state.rs',import.meta.url),'utf8');
 const panels=readFileSync(new URL('../src/presentation/panels/node_authoring.rs',import.meta.url),'utf8');
 for(const m of ['set-editor-node-hidden','set-editor-node-locked','set-editor-selection-filter','hide-editor-selection','lock-editor-selection','isolate-editor-selection','clear-editor-isolate','show-all-editor-nodes','unlock-all-editor-nodes']){
  assert.ok(routes.includes('"'+m+'"'),m);
 }
 assert.match(routes,/Some\(c\.scene_document_epoch\(\)\)/);
 assert.match(panels,/ctx\.scene_document_epoch\(\)/);
 assert.doesNotMatch(state,/serde::Serialize|serde::Deserialize/);
});
test('GD3b Batch Hierarchy Edit is a registered preview panel and multi-F2 route',()=>{
 const routes=readFileSync(new URL('../src/application/messages.rs',import.meta.url),'utf8');
 const core=readFileSync(new URL('../src/presentation/core_extension.rs',import.meta.url),'utf8');
 const menu=manifest.contributions.menu.find(m=>m.path==='Node'&&m.label==='Batch Hierarchy Edit...');
 assert.equal(menu?.message,'open-hierarchy-batch');
 assert.match(routes,/r\.on\("open-hierarchy-batch"/);
 assert.match(core,/h\.register_panel\("hierarchy-batch"/);
 const plan=readFileSync(new URL('../src/application/hierarchy_edit.rs',import.meta.url),'utf8');
 assert.match(plan,/Value::Node\(Some\(id\)\)/);
 assert.match(plan,/Value::Array\(items\)/);
 assert.match(plan,/Value::Object\{fields/);
 assert.match(plan,/SceneRevision::of_scene/);
});
test('GD3c reusable content, Group and Ungroup use registered routes',()=>{
 const core=readFileSync(new URL('../src/presentation/core_extension.rs',import.meta.url),'utf8');
 const routes=readFileSync(new URL('../src/application/messages.rs',import.meta.url),'utf8');
 const menu=manifest.contributions.menu;
 for(const m of ['group-selected','ungroup-selected']){
  assert.equal(menu.filter(x=>x.message===m).length,1);
  assert.ok(routes.includes('"'+m+'"'));
 }
 assert.match(core,/register_panel\("reusable-content"/);
 assert.ok(routes.includes('"reusable-content-action"'));
 const graph=readFileSync(new URL('../src/application/context/reusable_content.rs',import.meta.url),'utf8');
 assert.match(graph,/Prefab dependency cycle/);
 assert.match(graph,/MAX_VISITED/);
});

test('EV8 retired Signals panel/schema/export path is absent; offline migration remains',()=>{
 const core=readFileSync(new URL('../src/presentation/core_extension.rs',import.meta.url),'utf8');
 const inspector=readFileSync(new URL('../src/presentation/panels/inspector.rs',import.meta.url),'utf8');
 const mapping=JSON.parse(readFileSync(new URL('../data/export/cocos38-mapping.json',import.meta.url),'utf8'));
 const health=readFileSync(new URL('../src/presentation/panels/project_health.rs',import.meta.url),'utf8');
 assert.ok(!manifest.contributions.menu.some(m=>m.args?.panel==='signals'));
 assert.doesNotMatch(core,/register_panel\("signals"/);
 assert.doesNotMatch(inspector,/"panel":"signals"/);
 assert.ok(!Object.hasOwn(mapping.components['cc.Button'],'serializedClickSignals'));
 assert.ok(!manifest.contributions.components.find(c=>c.id==='cc.Button').properties.some(p=>p.name==='serializedClickSignals'));
 assert.match(health,/event-migration plan/);
});
test('EV8 five GD3d offline action IDs map to the new typed native callable inventory',()=>{
 const offline=readFileSync(new URL('../src/domain/signals/legacy_offline.rs',import.meta.url),'utf8');
 const rows=JSON.parse(readFileSync(new URL('../cocos-shared/engine-features/ev4-callables.json',import.meta.url),'utf8'));
 const legacy=[...offline.matchAll(/"(cc\.[A-Za-z]+\.Set[A-Za-z]+\.v1)"/g)].map(m=>m[1]).sort();
 assert.equal(legacy.length,5);
 assert.deepEqual(legacy,rows.map(([cls,name])=>cls+'.'+name+'.v1').sort());
});
test('GD4a Asset Identity registration and stable build identity are routed',()=>{
 const core=readFileSync(new URL('../src/presentation/core_extension.rs',import.meta.url),'utf8');
 const panel=readFileSync(new URL('../src/presentation/panels/assets.rs',import.meta.url),'utf8');
 const build=readFileSync(new URL('../src/infrastructure/build/mod.rs',import.meta.url),'utf8');
 const fs=readFileSync(new URL('../src/infrastructure/fs_repos.rs',import.meta.url),'utf8');
 assert.ok(manifest.contributions.menu.some(m=>m.label==='Asset Identity...'&&m.args?.panel==='asset-identity'));
 assert.match(core,/register_panel\("asset-identity"/);
 assert.match(panel,/"panel":"asset-identity"/);
 assert.match(build,/catalog\.insert_with_uuid/);
 assert.match(build,/identities\.resolve\(&url\)/);
 assert.match(fs,/index\.remap_prefix\(url,&dest\)/);
});

test("GD6c TileSet and TileMap use editor asset types and a registered authoring panel", () => {
 const {contributions:c}=JSON.parse(readFileSync(new URL("../data/builtin/package.json",import.meta.url),"utf8"));
 for(const id of ["tileset","tilemap"]){
  assert.ok(c.asset_types.some(t=>t.id===id&&t.extensions.includes(id)));
 }
 assert.ok(c.menu.some(m=>m.message==="open-panel"&&m.args?.panel==="tile-authoring"));
 assert.match(readFileSync(new URL("../src/presentation/core_extension.rs",import.meta.url),"utf8"),/register_panel\("tile-authoring"/);
});

test("GD7a actual Scene 3D panel has a separate registered route",()=>{
 const item=manifest.contributions.menu.find(m=>m.path==="Panel"&&m.label==="Scene 3D");
 assert.deepEqual(item?.args,{panel:"scene-3d"});
 assert.match(readFileSync(new URL("../src/presentation/core_extension.rs",import.meta.url),"utf8"),/register_panel\("scene-3d"/);
 const ui=readFileSync(new URL("../src/presentation/panels/scene3d.rs",import.meta.url),"utf8");
 assert.match(ui,/accepted_frame\(ctx\)/);
 assert.doesNotMatch(ui,/ctx\.camera_frame/);
});
