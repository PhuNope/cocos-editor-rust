'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { SerializableMap } = require('./dist/SerializableMap');
const { SerializeReference, SerializeRecord, SerializeMap, getSerializationFields } = require('./dist/SerializationMetadata');
const { ManagedGraphCodec } = require('./dist/ManagedGraph');
const ref = {kind:'managed-reference',interfaceId:'attack',nullable:true};
const root = {a:ref,b:ref,list:{kind:'array',element:ref}};
let constructed = 0;
class Attack {
    constructor(){ constructed++; this.damage=20; this.next=null; this.before=0; this.after=0; }
    onBeforeSerialize(){this.before++;}
    onAfterDeserialize(){this.after++;assert.equal(this.next.next,this);}
}
class Host {
    constructor(){this.a=null;this.b=null;this.list=[];this.loaded=false;}
    onAfterDeserialize(){assert.equal(this.a,this.b);assert.equal(this.a.next.next,this.a);this.loaded=true;}
}
const bindings=[{classId:'Attack',ctor:Attack,fields:{damage:{kind:'number'},next:ref},interfaceIds:['attack'],baseClassIds:['Base']}];
function fixture(){const host=new Host();host.a=new Attack();host.b=host.a;host.a.next=new Attack();host.a.next.next=host.a;host.list=[host.a.next,null,host.a];return host;}
function document(){return JSON.parse(JSON.stringify(new ManagedGraphCodec(bindings).encode(fixture(),root)));}
test('Map preserves object identity, order and fluent API',()=>{
    const a={x:1},b={x:1};const m=new SerializableMap([[a,1],[b,2]]);assert.equal(m.set(a,3),m);assert.equal(m.size,2);assert.equal(m.get({x:1}),undefined);a.x=4;assert.equal(m.get(a),3);assert.deepEqual([...m.keys()],[a,b]);m.delete(a);m.set(a,4);assert.deepEqual([...m],[[b,2],[a,4]]);const seen=[];m.forEach((v,k,map)=>{assert.equal(map,m);seen.push(v)});assert.deepEqual(seen,[2,4]);m.clear();assert.equal(m.size,0);
});
test('decorators collect inherited metadata without mutating base',()=>{
    class Base{} class Derived extends Base{} SerializeReference()(Base.prototype,'item');SerializeRecord()(Derived.prototype,'counts');SerializeMap()(Derived.prototype,'weights');assert.deepEqual([...getSerializationFields(new Derived())],[['counts','record'],['weights','map'],['item','reference']]);assert.deepEqual([...getSerializationFields(new Base())],[['item','reference']]);assert.throws(()=>SerializeMap()(Base.prototype,'item'),/Duplicate/);assert.throws(()=>SerializeMap()(Base,'static'),/instance/);assert.throws(()=>SerializeMap()(Base.prototype,'__proto__'),/safe/);
});
test('managed graph roundtrip preserves cycles, aliasing, null, class and callbacks',()=>{
    const codec=new ManagedGraphCodec(bindings), h=fixture(), doc=codec.encode(h,root);assert.equal(h.a.before,1);assert.equal(h.a.next.before,1);assert.equal(Object.keys(doc.managed_objects).length,2);const cloned=codec.decode(JSON.parse(JSON.stringify(doc)),()=>new Host(),root);assert.ok(cloned.a instanceof Attack);assert.equal(cloned.a,cloned.b);assert.equal(cloned.a.next,cloned.list[0]);assert.equal(cloned.list[1],null);assert.equal(cloned.a.next.next,cloned.a);assert.notEqual(cloned.a,h.a);assert.equal(cloned.a.after,1);assert.equal(cloned.a.next.after,1);assert.equal(cloned.loaded,true);assert.deepEqual(codec.encode(cloned,root),doc);
});
test('reordering preserves managed IDs within host session',()=>{
    const h=fixture(), codec=new ManagedGraphCodec(bindings);const first=codec.encode(h,root);h.list.reverse();const second=codec.encode(h,root);assert.deepEqual(second.props.a,first.props.a);assert.deepEqual(second.props.list.v,first.props.list.v.slice().reverse());assert.deepEqual(second.managed_objects,first.managed_objects);
});
test('malformed data rejected before allocation or host factory',()=>{
    for(const corrupt of [d=>d.props.a.v='r999',d=>d.managed_objects.r1.type_id='Unknown',d=>d.managed_objects.r1.fields.damage={t:'int',v:Infinity},d=>d.managed_objects.r3={...d.managed_objects.r1},d=>Object.defineProperty(d.props,'__proto__',{value:{t:'null'},enumerable:true}),d=>d.serialization_version=2]){
        const d=document();corrupt(d);const before=constructed;let factory=0;assert.throws(()=>new ManagedGraphCodec(bindings).decode(d,()=>{factory++;return new Host()},root));assert.equal(constructed,before);assert.equal(factory,0);
    }
});
test('wrong type constraint, unregistered object, undefined and unsafe fields fail',()=>{
    const h=fixture(), codec=new ManagedGraphCodec(bindings);assert.throws(()=>codec.encode(h,{a:{kind:'managed-reference',classId:'Other'}}),/Incompatible/);assert.throws(()=>codec.encode({a:{}},{a:ref}),/Unregistered/);assert.throws(()=>codec.encode({},{a:ref}),/Expected managed/);assert.throws(()=>codec.encode(h,JSON.parse('{"__proto__":{"kind":"string"}}')),/Unsafe field/);assert.throws(()=>new ManagedGraphCodec([...bindings,...bindings]),/duplicate binding/);
});
test('reentrant callback rejects and releases codec guard',()=>{
    const h=fixture(),codec=new ManagedGraphCodec(bindings);h.onBeforeSerialize=()=>codec.encode(h,root);assert.throws(()=>codec.encode(h,root),/Reentrant/);delete h.onBeforeSerialize;assert.equal(codec.encode(h,root).serialization_version,1);
});

test('record roundtrip sorts keys and preserves nested managed aliases',()=>{
    const h=fixture(), codec=new ManagedGraphCodec(bindings), schema={...root,counts:{kind:'record',key:{kind:'string'},value:{kind:'array',element:ref},partial:false}};
    h.counts={z:[h.a.next],a:[h.a,null]};const doc=codec.encode(h,schema);
    assert.deepEqual(doc.props.counts.v.map(e=>e.key),['a','z']);
    const copy=codec.decode(JSON.parse(JSON.stringify(doc)),()=>new Host(),schema);
    assert.equal(Object.getPrototypeOf(copy.counts),null);assert.equal(copy.counts.a[0],copy.a);assert.equal(copy.counts.z[0],copy.a.next);assert.equal(copy.counts.a[1],null);
    assert.deepEqual(codec.encode(copy,schema),doc);
});
test('map object keys share identity with fields and values and preserve order',()=>{
    const h=fixture(), codec=new ManagedGraphCodec(bindings), schema={...root,weights:{kind:'map',key:{kind:'managed-reference',interfaceId:'attack'},value:ref}};
    h.weights=new SerializableMap([[h.a.next,h.a],[h.a,h.a.next]]);const doc=codec.encode(h,schema);
    const copy=codec.decode(JSON.parse(JSON.stringify(doc)),()=>new Host(),schema);
    assert.ok(copy.weights instanceof SerializableMap);assert.deepEqual([...copy.weights.keys()],[copy.a.next,copy.a]);assert.equal(copy.weights.get(copy.a.next),copy.a);assert.equal(copy.weights.get(copy.a),copy.a.next);assert.equal(copy.weights.has(h.a),false);
    copy.a.damage=99;assert.equal(copy.weights.get(copy.a),copy.a.next);copy.a.damage=20;assert.deepEqual(codec.encode(copy,schema),doc);
});
test('required and partial record keys, numeric key canonicalization and null',()=>{
    const codec=new ManagedGraphCodec([]), value={kind:'number'}, key={kind:'literal-keys',values:['fire','ice']};
    const full={r:{kind:'record',key,value,partial:false}};assert.throws(()=>codec.encode({r:{fire:1}},full),/Missing required/);assert.throws(()=>codec.encode({r:{fire:1,ice:2,other:3}},full),/Unknown literal/);
    const partial={r:{...full.r,partial:true,nullable:true}};assert.equal(codec.decode(codec.encode({r:null},partial),()=>({}),partial).r,null);
    const empty=codec.decode(codec.encode({r:{}},partial),()=>({}),partial).r;assert.deepEqual(Object.keys(empty),[]);
    const numeric={r:{kind:'record',key:{kind:'number'},value,partial:false}};assert.throws(()=>codec.encode({r:{'01':1}},numeric),/Noncanonical/);assert.equal(codec.decode(codec.encode({r:{'1.5':2}},numeric),()=>({}),numeric).r['1.5'],2);
});
test('duplicate map and record entries rejected before managed allocation',()=>{
    const h=fixture(), schema={...root,m:{kind:'map',key:{kind:'managed-reference',interfaceId:'attack'},value:ref},r:{kind:'record',key:{kind:'string'},value:ref,partial:false}};h.m=new SerializableMap([[h.a,h.a.next]]);h.r={a:h.a};const codec=new ManagedGraphCodec(bindings);
    for(const change of [d=>d.props.m.v.push(d.props.m.v[0]),d=>d.props.r.v.push(d.props.r.v[0]),d=>d.props.r.v[0].key='__proto__',d=>d.props.m.v[0].key.v='r999']){
        const d=JSON.parse(JSON.stringify(codec.encode(h,schema)));change(d);const before=constructed;let called=false;assert.throws(()=>codec.decode(d,()=>{called=true;return new Host()},schema));assert.equal(constructed,before);assert.equal(called,false);
    }
});
test('nested maps and primitive key distinction, unsafe and unsupported keys',()=>{
    const codec=new ManagedGraphCodec([]), schema={m:{kind:'map',key:{kind:'literal-keys',values:[1,'1']},value:{kind:'record',key:{kind:'string'},value:{kind:'boolean'},partial:false}}};
    const h={m:new SerializableMap([[1,{a:true}],['1',{a:false}]])};const copy=codec.decode(codec.encode(h,schema),()=>({}),schema);assert.deepEqual([...copy.m.keys()],[1,'1']);assert.equal(copy.m.get(1).a,true);assert.equal(copy.m.get('1').a,false);
    assert.throws(()=>codec.encode({m:new SerializableMap([[null,{}]])},schema),/Unknown literal/);
    const record={r:{kind:'record',key:{kind:'string'},value:{kind:'number'},partial:false}};assert.throws(()=>codec.encode({r:JSON.parse('{"__proto__":1}')},record),/Unsafe record key/);
    const cycle={};cycle.self=cycle;assert.throws(()=>codec.encode({r:cycle},{r:{kind:'record',key:{kind:'string'},partial:false,value:record.r}}),/Cyclic collection/);
});

const externalRule=(referenceKind,classId)=>({kind:'external-reference',referenceKind,classId});
function externalFixture(){
    const sword={id:'item/sword',kind:'scriptable',classId:'Item'}, frame={id:'atlas#frame',kind:'asset',classId:'cc.SpriteFrame'}, node={id:'node/1',kind:'node',classId:'cc.Node'}, component={id:'component/1',kind:'component',classId:'Player'};
    const objects=[sword,frame,node,component]; let resolutions=0;
    const resolver={identify:(v,k)=>objects.includes(v)&&v.kind===k?v.id:undefined,resolve:(k,id)=>{resolutions++;return objects.find(v=>v.kind===k&&v.id===id)},isAssignable:(v,s)=>v.kind===s.referenceKind&&v.classId===s.classId};
    return {sword,frame,node,component,resolver,objects,resolutions:()=>resolutions};
}
test('external map keys and nested values retain preloaded canonical identity',()=>{
    const f=externalFixture(), item=externalRule('scriptable','Item'), sprite=externalRule('asset','cc.SpriteFrame');
    const schema={item,inventory:{kind:'map',key:item,value:{kind:'number'}},sprites:{kind:'record',partial:false,key:{kind:'string'},value:sprite},targets:{kind:'map',key:externalRule('node','cc.Node'),value:externalRule('component','Player')}};
    const host={item:f.sword,inventory:new SerializableMap([[f.sword,3]]),sprites:{icon:f.frame},targets:new SerializableMap([[f.node,f.component]])};
    const codec=new ManagedGraphCodec([],{scope:'scene',resolver:f.resolver}), doc=codec.encode(host,schema);
    assert.deepEqual(doc.props.item,{t:'external_ref',v:{kind:'scriptable',id:'item/sword'}});assert.equal(Object.keys(doc.managed_objects).length,0);
    const before=f.resolutions();const copy=codec.decode(JSON.parse(JSON.stringify(doc)),()=>({onAfterDeserialize(){assert.equal(this.inventory.get(this.item),3)}}),schema);
    assert.equal(f.resolutions()-before,4);assert.equal(copy.item,f.sword);assert.equal(copy.inventory.get(f.sword),3);assert.equal(copy.sprites.icon,f.frame);assert.equal(copy.targets.get(f.node),f.component);assert.deepEqual(codec.encode(copy,schema),doc);
});
test('external identity inside managed fields resolves before callbacks',()=>{
    const f=externalFixture(), asset=externalRule('asset','cc.SpriteFrame');
    class Data{onAfterDeserialize(){assert.equal(this.icon,f.frame)}}
    const binding={classId:'Data',ctor:Data,fields:{icon:asset}}, schema={data:{kind:'managed-reference',classId:'Data'},icon:asset};
    const data=new Data();data.icon=f.frame;const codec=new ManagedGraphCodec([binding],{scope:'asset',resolver:f.resolver});const copy=codec.decode(codec.encode({data,icon:f.frame},schema),()=>({}),schema);
    assert.equal(copy.data.icon,copy.icon);assert.equal(copy.icon,f.frame);
});
test('external preflight rejects missing, wrong-kind, wrong-class, duplicate and alias keys',()=>{
    const f=externalFixture(), key=externalRule('scriptable','Item'), schema={...root,inventory:{kind:'map',key,value:{kind:'number'}}};const host=fixture();host.inventory=new SerializableMap([[f.sword,3]]);
    const codec=new ManagedGraphCodec(bindings,{scope:'scene',resolver:f.resolver});const doc=codec.encode(host,schema);
    for(const change of [d=>d.props.inventory.v[0].key.v.id='missing',d=>d.props.inventory.v[0].key.v.kind='asset',d=>d.props.inventory.v[0].key.v.extra=1,d=>d.props.inventory.v.push({key:{t:'external_ref',v:{id:f.sword.id,kind:'scriptable'}},value:{t:'int',v:9}})]){
        const broken=JSON.parse(JSON.stringify(doc));change(broken);const before=constructed;let called=false;assert.throws(()=>codec.decode(broken,()=>{called=true;return new Host()},schema));assert.equal(constructed,before);assert.equal(called,false);
    }
    const wrong={...schema,inventory:{...schema.inventory,key:{...key,classId:'Other'}}};assert.throws(()=>codec.decode(doc,()=>new Host(),wrong),/Incompatible external/);
    const alias=JSON.parse(JSON.stringify(doc));alias.props.inventory.v[0].key.v.id='alias';const resolver={...f.resolver,resolve:(k,id)=>id==='alias'?f.sword:f.resolver.resolve(k,id)};
    assert.throws(()=>new ManagedGraphCodec(bindings,{scope:'scene',resolver}).decode(alias,()=>new Host(),schema),/Noncanonical/);
});
test('scope, resolver requirement, overlapping graph and noncanonical encode fail',()=>{
    const f=externalFixture(), node=externalRule('node','cc.Node'), schema={n:node}, host={n:f.node};
    assert.throws(()=>new ManagedGraphCodec([]).encode(host,schema),/resolver and scope/);
    assert.throws(()=>new ManagedGraphCodec([],{scope:'asset',resolver:f.resolver}).encode(host,schema),/Asset scope/);
    const doc=new ManagedGraphCodec([],{scope:'scene',resolver:f.resolver}).encode(host,schema);assert.throws(()=>new ManagedGraphCodec([],{scope:'asset',resolver:f.resolver}).decode(doc,()=>({}),schema),/Asset scope/);
    assert.throws(()=>new ManagedGraphCodec([],{scope:'scene',resolver:{...f.resolver,resolve:()=>({...f.node}),identify:()=>f.node.id,isAssignable:()=>true}}).encode(host,schema),/original instance/);
    const h=fixture(), fake={identify:()=> 'x',resolve:()=>h.a,isAssignable:()=>true};assert.throws(()=>new ManagedGraphCodec(bindings,{scope:'scene',resolver:fake}).encode({n:h.a},schema),/overlaps managed/);
    assert.throws(()=>new ManagedGraphCodec([],{scope:'scene',resolver:f.resolver}).decode(doc,()=>f.node,schema),/Invalid host factory/);
});

test('inline objects are copied by value but nested managed refs retain identity',()=>{
    class Stats{constructor(){this.hp=10;this.attack=null;this.before=0;this.after=0;}onBeforeSerialize(){this.before++;}onAfterDeserialize(){this.after++;assert.equal(this.attack.next.next,this.attack);}}
    const binding={classId:'Stats',ctor:Stats,fields:{hp:{kind:'number'},attack:ref}}, inline={kind:'object',classId:'Stats'};
    const schema={...root,stats:inline,records:{kind:'record',key:{kind:'string'},value:inline,partial:false},maps:{kind:'map',key:{kind:'string'},value:inline}};
    const h=fixture(), stats=new Stats();stats.attack=h.a;h.stats=stats;h.records={a:stats};h.maps=new SerializableMap([['a',stats]]);
    const codec=new ManagedGraphCodec([...bindings,binding]), doc=codec.encode(h,schema);assert.equal(stats.before,1);assert.equal(Object.keys(doc.managed_objects).length,2);
    const copy=codec.decode(JSON.parse(JSON.stringify(doc)),()=>new Host(),schema);assert.ok(copy.stats instanceof Stats);assert.notEqual(copy.stats,copy.records.a);assert.notEqual(copy.stats,copy.maps.get('a'));assert.equal(copy.stats.attack,copy.a);assert.equal(copy.records.a.attack,copy.a);assert.equal(copy.maps.get('a').attack,copy.a);assert.equal(copy.stats.after,1);assert.deepEqual(codec.encode(copy,schema),doc);
});
test('inline nested managed references in managed object fields count as reachable',()=>{
    class Data{} class Holder{} class Leaf{}
    const inline={kind:'object',classId:'Data'}, leafRef={kind:'managed-reference',classId:'Leaf'}, holderRef={kind:'managed-reference',classId:'Holder'};
    const bs=[{classId:'Data',ctor:Data,fields:{leaf:leafRef}},{classId:'Leaf',ctor:Leaf,fields:{}},{classId:'Holder',ctor:Holder,fields:{data:inline}}];
    const holder=new Holder();holder.data=new Data();holder.data.leaf=new Leaf();const codec=new ManagedGraphCodec(bs), schema={holder:holderRef};
    const doc=codec.encode({holder},schema);assert.equal(Object.keys(doc.managed_objects).length,2);const copy=codec.decode(doc,()=>({}),schema);assert.ok(copy.holder.data instanceof Data);assert.ok(copy.holder.data.leaf instanceof Leaf);
});
test('inline rejects wrong class, inline cycles, and malformed data before construction',()=>{
    let allocations=0;class Data{constructor(){allocations++;this.child=null;}}class Derived extends Data{}
    const inline={kind:'object',classId:'Data',nullable:true}, codec=new ManagedGraphCodec([{classId:'Data',ctor:Data,fields:{child:inline}}]), schema={data:inline};
    assert.throws(()=>codec.encode({data:new Derived()},schema),/exact inline class/);const data=new Data();data.child=data;assert.throws(()=>codec.encode({data},schema),/Cyclic inline/);data.child=null;
    const doc=codec.encode({data},schema);for(const corrupt of [d=>d.props.data.v.type_id='Other',d=>d.props.data.v.schema_version=2,d=>d.props.data.v.fields.extra={t:'null'}]){const broken=JSON.parse(JSON.stringify(doc));corrupt(broken);const before=allocations;let called=false;assert.throws(()=>codec.decode(broken,()=>{called=true;return {}},schema));assert.equal(allocations,before);assert.equal(called,false);}
    assert.throws(()=>codec.encode({data:null},{data:{...inline,classId:'Missing'}}),/Unknown inline class/);
});
test('asset scope validates transitive schemas even when collections empty or refs null',()=>{
    const f=externalFixture(), node={...externalRule('node','cc.Node'),nullable:true};class Data{} class Variant{}
    const inline={kind:'object',classId:'Data',nullable:true}, bs=[{classId:'Data',ctor:Data,fields:{node}},{classId:'Variant',ctor:Variant,interfaceIds:['variant'],fields:{data:inline}}];
    const codec=new ManagedGraphCodec(bs,{scope:'asset',resolver:f.resolver});
    for(const [host,schema] of [[{r:[]},{r:{kind:'array',element:node}}],[{r:null},{r:inline}],[{r:null},{r:{kind:'managed-reference',interfaceId:'variant',nullable:true}}]]){assert.throws(()=>codec.encode(host,schema),/Asset scope/);}
    const schema={r:{kind:'managed-reference',interfaceId:'variant',nullable:true}};const doc=new ManagedGraphCodec(bs,{scope:'scene',resolver:f.resolver}).encode({r:null},schema);let called=false;assert.throws(()=>codec.decode(doc,()=>{called=true;return {}},schema),/Asset scope/);assert.equal(called,false);
    assert.deepEqual(codec.encode({ok:1},{ok:{kind:'number'}}).props.ok,{t:'int',v:1});
});

test('Rust managed editor fixture roundtrips actual TypeScript codec with stable aliases and map keys',()=>{
    const metadata=require('./fixtures/managed-editor-schema.json');
    const doc=require('./fixtures/managed-editor-graph.json');
    const fields=c=>Object.fromEntries(c.fields.map(f=>[f.name,f.schema]));
    class AttackFixture {}
    class StatsFixture {}
    const classes={Attack:AttackFixture,Stats:StatsFixture};
    const bindings=metadata.classes.filter(c=>c.managedEligible).map(c=>({classId:c.classId,ctor:classes[c.classId],fields:fields(c),baseClassIds:c.baseClassIds,interfaceIds:c.interfaces}));
    const schema=fields(metadata.classes.find(c=>c.classId==='Host'));
    const icon={id:'atlas#frame'};
    const resolver={identify:(v,k)=>v===icon&&k==='asset'?icon.id:undefined,resolve:(k,id)=>k==='asset'&&id===icon.id?icon:undefined,isAssignable:(v,s)=>v===icon&&s.classId==='cc.SpriteFrame'};
    const codec=new ManagedGraphCodec(bindings,{scope:'scene',resolver});
    const copy=codec.decode(doc,()=>({}),schema);
    assert.equal(copy.primary,copy.secondary);
    assert.equal(copy.primary.next.next,copy.primary);
    assert.equal(copy.list[0],copy.primary.next);
    assert.equal(copy.record['a.b[0]'].linked,copy.list[0]);
    assert.equal(copy.map.get(copy.list[0]),copy.primary);
    assert.deepEqual([...copy.mixed.keys()],[1,'1']);
    assert.equal(copy.icon,icon);
    assert.deepEqual(JSON.parse(JSON.stringify(codec.encode(copy,schema))),doc);
    assert.throws(()=>new ManagedGraphCodec(bindings,{scope:'asset',resolver}).decode(doc,()=>({}),schema),/Asset scope/);
});
