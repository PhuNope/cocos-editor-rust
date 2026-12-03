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
