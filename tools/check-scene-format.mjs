// Static Phase 3.1 contract verification. Does not boot or deserialize in the engine.
import { readFileSync } from 'node:fs';
const read = (p) => JSON.parse(readFileSync(new URL('../'+p, import.meta.url), 'utf8'));
function checkContract(map,manifest,fixtures){
 const assert=(ok,msg)=>{if(!ok)throw Error(msg);};
 const types=manifest.contributions.components; 
 assert(Array.isArray(types),"components must be an array");
 const schema=Object.fromEntries(types.map(s=>[s.id,s]));
 const native=Object.values(fixtures).flat();
 let propertyCount=0,referenceCount=0;
 for(const [type,props] of Object.entries(map.components)){
   const s=schema[type];assert(s,`missing schema ${type}`);
   const records=native.filter(r=>r.__type__===type);assert(records.length,`missing native fixture for ${type}`);
   for(const prop of s.properties){
      const m=props[prop.name];assert(m,`unmapped ${type}.${prop.name}`);
      const expected=({"size":"vec2","component-ref":"node","node-ref":"node","asset-ref":"asset","flag":"bool"})[m.kind]??m.kind;
      assert(expected===prop.kind,`kind mismatch ${type}.${prop.name}`);
      const examples=records.filter(r=>Object.hasOwn(r,m.target));
      assert(examples.length,`missing native field ${type}.${m.target}`);
      for(const r of examples){
         const v=r[m.target]; const prefix=`${type}.${m.target}`;
         if(m.kind==="size")assert(v?.__type__==="cc.Size"&&typeof v.width==="number"&&typeof v.height==="number",prefix);
         else if(m.kind==="vec2"||m.kind==="color")assert(v?.__type__===(m.kind==="vec2"?"cc.Vec2":"cc.Color"),prefix);
         else if(m.kind==="asset-ref")assert(v===null||typeof v.__uuid__==="string",prefix);
         else if(m.kind==="component-ref"||m.kind==="node-ref")assert(v===null||Number.isInteger(v.__id__),prefix);
         else if(m.kind==="int"||m.kind==="enum"||m.kind==="flag")assert(Number.isInteger(v),prefix);
         else if(m.kind==="float")assert(typeof v==="number"&&Number.isFinite(v),prefix);
         else assert(typeof v===(m.kind==="bool"?"boolean":"string"),prefix);
      }
      propertyCount++;
   }
   assert(Object.keys(props).length===s.properties.length,`stale mapping ${type}`);
 }
 for(const [file,table] of Object.entries(fixtures)){
   assert(Array.isArray(table)&&table.length>1,`${file}: expected object table`);
   const scene=file.endsWith(".scene"),root=table[0];
   assert(root.__type__===(scene?"cc.SceneAsset":"cc.Prefab"),`${file}: asset type`);
   const rootIndex=(scene?root.scene:root.data)?.__id__;
   assert(table[rootIndex]?.__type__===(scene?"cc.Scene":"cc.Node"),`${file}: root type`);
   function walk(v){
     if(v===null||typeof v!=="object")return;
     if(Object.hasOwn(v,"__id__")){assert(Number.isInteger(v.__id__)&&v.__id__>=0&&v.__id__<table.length,`${file}: dangling object reference`);referenceCount++;}
     if(Object.hasOwn(v,"__uuid__")){assert(typeof v.__uuid__==="string"&&v.__uuid__.length>0,`${file}: empty asset reference`);referenceCount++;}
     for(const item of Object.values(v))walk(item);
   }
   walk(table);
   for(const r of table){
      if(!r||typeof r!=='object')continue;
      assert(!['cc.ClickEvent','cc.SerializedSignalBinding'].includes(r.__type__),file+': retired class');
      const legacy=retiredMap[r.__type__]||{};
      for(const key of Object.keys(legacy))assert(!Object.hasOwn(r,key),file+': retired field '+key);
      if(['cc.Button','cc.Toggle'].includes(r.__type__))assert(!Object.hasOwn(r,'serializedClickSignals'),file+': retired signal field');
   }
   if(file==='ev8-typed-signals.prefab'){
      const button=table.find(r=>r.__type__==='cc.Button');
      const carrier=JSON.parse(button._managedGraphDocument);
      const event=carrier.document.props.clickEvent.v;
      assert(event.bindings.length===6&&event.bindings[0].listenerId==='click-1',file+': typed listener order');
      const refs=button._managedGraphReferences;
      assert(table[refs[0].__id__].__type__==='cc.Label',file+': wrong typed component reference');
      for(const row of event.bindings){const p=row.method.parameters[0];assert(row.arguments[0].source==='constant'&&typeof row.arguments[0].value===p.type,file+': typed scalar mismatch');}
   }
   for(let i=0;i<table.length;i++){
      const n=table[i];
      if(n.__type__!=="cc.Node"&&n.__type__!=="cc.Scene")continue;
      for(const child of n._children??[]){assert(table[child.__id__]?._parent?.__id__===i,`${file}: parent/child mismatch`);}
      for(const comp of n._components??[]){assert(table[comp.__id__]?.node?.__id__===i,`${file}: component owner mismatch`);}
   }
 }
 return {fixtures:Object.keys(fixtures).length,objects:native.length,components:Object.keys(map.components).length,properties:propertyCount,references:referenceCount};
}
const mapping=read('data/export/cocos38-mapping.json');
const retiredMap=read('cocos-shared/engine-features/ev7-legacy-events.json');
const fixtures=Object.fromEntries(["scene-2d.scene","Sprite.prefab","Label.prefab","Button.prefab","Layout.prefab"].map(name=>[name,read('tests/fixtures/cocos38/'+name)]));
// Source-audited Sorting2D extension, kept separate from upstream fixture files.
fixtures['sorting.prefab'] = read('tests/fixtures/managed-game/sorting.prefab');
fixtures['ev8-typed-signals.prefab'] = read('tests/fixtures/managed-game/ev8-typed-signals.prefab');
// Exact Rust export of audited EV4 ordinary native UI fields.
fixtures['ev4-ui.prefab'] = read('tests/fixtures/managed-game/ev4-ui.prefab');
fixtures['ev7-media.prefab'] = read('tests/fixtures/managed-game/ev7-media.prefab');
console.log(JSON.stringify(checkContract(mapping,read('data/builtin/package.json'),fixtures),null,2));
// Negative controls target the new typed successor, not a retired exporter.
for(const mutate of [
 t=>{const b=t.find(r=>r.__type__==='cc.Button');const doc=JSON.parse(b._managedGraphDocument);doc.document.props.clickEvent.v.bindings[2].arguments[0].value="32";b._managedGraphDocument=JSON.stringify(doc);},
 t=>{const i=t.findIndex(r=>r.__type__==='cc.Button');t[i]._managedGraphReferences[0]={__id__:i};},
 t=>{t.find(r=>r.__type__==='cc.Button').clickEvents=[];},
]){
 const bad=structuredClone(fixtures);mutate(bad['ev8-typed-signals.prefab']);let rejected=false;
 try{checkContract(mapping,read('data/builtin/package.json'),bad);}catch(e){if(!/typed scalar mismatch|wrong typed component reference|retired field/.test(String(e)))throw e;rejected=true;}
 if(!rejected)throw Error("Invalid EV8 fixture accepted");
}

// Source-audited custom Engine physics contract, separate from original Cocos fixtures.
console.log(JSON.stringify(checkContract(read('data/export/physics2d-mapping.json'),read('data/builtin/package.json'),{
    'physics.scene':read('tests/fixtures/physics/physics.scene')
}),null,2));
