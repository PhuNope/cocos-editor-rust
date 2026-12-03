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
