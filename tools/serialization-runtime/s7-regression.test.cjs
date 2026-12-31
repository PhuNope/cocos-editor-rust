'use strict';
const test=require('node:test'),assert=require('node:assert/strict');
const {ManagedGraphCodec,ManagedGraphRegistry}=require('./dist/ManagedGraph');
const {parseManagedJson,checkedJsonSize}=require('./dist/ManagedWireGuard');
const {SerializableMap}=require('./dist/SerializableMap');
let constructors=0;
class Link{constructor(){constructors++;this.n=0;this.next=null;}}
const ref={kind:'managed-reference',classId:'Link'},bindings=[{classId:'Link',ctor:Link,fields:{n:{kind:'number'},next:ref}}];
const schema={head:ref,record:{kind:'record',key:{kind:'string'},value:ref,partial:false},map:{kind:'map',key:ref,value:ref}};
const fixture=(n=2,count=2)=>{const objects=Array.from({length:n},(_,i)=>Object.assign(new Link(),{n:i}));objects.forEach((o,i)=>o.next=objects[(i+1)%n]);const record=Object.create(null);for(let i=0;i<count;i++)record['key'+String(i).padStart(5,'0')]=objects[i%n];return {head:objects[0],record,map:new SerializableMap(objects.map(o=>[o,o.next]))};};
test('S7 strict wire rejects duplicate escaped member, extra tag fields, accessors, sparse data and oversized Unicode',()=>{
    const codec=new ManagedGraphCodec(bindings),valid=codec.encode(fixture(),schema),text=JSON.stringify(valid);
    for(const bad of [
        text.replace('"serialization_version":1','"serialization_version":1,"\\u0073erialization_version":1'),
        text.replace('"t":"managed_ref"','"t":"null","t":"managed_ref"'),
        text.replace('"r1":{','"r1":{},"r1":{'),
        '{"__proto__":1}',
        '{"x":"\\ud800"}',
        '{"x":'+ '0'.repeat(200000) +'}',
    ])assert.throws(()=>parseManagedJson(bad));
    const before=constructors;
    let getterCalls=0;
    const invalid=structuredClone(valid);Object.defineProperty(invalid.props,'head',{enumerable:true,get(){getterCalls++;return valid.props.head;}});
    assert.throws(()=>codec.decode(invalid,()=>({}),schema),/accessors/);
    assert.equal(getterCalls,0);assert.equal(constructors,before);
    const badTag=structuredClone(valid);badTag.props.head.extra=1;
    assert.throws(()=>codec.decode(badTag,()=>({}),schema),/wire tag/);
    const badEntry=structuredClone(valid);badEntry.managed_objects.r1.extra=1;
    assert.throws(()=>codec.decode(badEntry,()=>({}),schema),/class or schema/);
    assert.throws(()=>checkedJsonSize([,1]),/Sparse/);
    assert.throws(()=>checkedJsonSize('😀'.repeat(300000)),/string exceeds/);
    assert.equal(codec.decodeJson(text,()=>({}),schema).head.next.next.n,0);
});
test('S7 immutable compiled registry isolates owners and rejects malformed fields/IDs',()=>{
    const registry=new ManagedGraphRegistry(bindings),frozen=registry.prepareFields(schema);
    assert.ok(Object.isFrozen(frozen));assert.ok(Object.isFrozen(frozen.record));
    const a=new ManagedGraphCodec(registry),b=new ManagedGraphCodec(registry);
    assert.deepEqual(a.encode(fixture(),frozen),b.encode(fixture(),frozen));
    assert.throws(()=>new ManagedGraphRegistry([{...bindings[0],baseClassIds:['Link']}]),/Cyclic/);
    assert.throws(()=>new ManagedGraphRegistry([{...bindings[0],interfaceIds:['x','x']}]),/Invalid/);
    assert.throws(()=>registry.prepareFields({bad:{kind:'number',unexpected:true}}),/Unknown schema/);
    assert.throws(()=>registry.prepareFields({_managedGraphDocument:{kind:'string'}}),/Unsafe field/);
});
test('S7 failed encode does not consume object IDs; canonical Record and ordered Map roundtrip',()=>{
    const codec=new ManagedGraphCodec(bindings),h=fixture();
    h.record.zzzz=undefined;
    assert.throws(()=>codec.encode(h,schema));
    delete h.record.zzzz;
    const good=codec.encode(h,schema);
    assert.equal(good.props.head.v,'r1');
    const clone=codec.decodeJson(JSON.stringify(good),()=>({}),schema);
    assert.equal(JSON.stringify(codec.encode(clone,schema)),JSON.stringify(good));
    const reversed={...clone,record:Object.fromEntries(Object.entries(clone.record).reverse())};
    assert.deepEqual(codec.encode(reversed,schema),good);
});
test('S7 measured large graph/Record/Map budget, deterministic roundtrip',()=>{
    const n=4000, count=12000, graph=new ManagedGraphRegistry(bindings),fields=graph.prepareFields(schema),codec=new ManagedGraphCodec(graph);
    const h=fixture(n,count),start=performance.now(),doc=codec.encode(h,fields),packed=JSON.stringify(doc);
    const encode=performance.now()-start,second=performance.now(),clone=codec.decodeJson(packed,()=>({}),fields),decode=performance.now()-second;
    assert.equal(Object.keys(doc.managed_objects).length,n);assert.equal(Object.keys(clone.record).length,count);assert.equal(clone.map.size,n);
    assert.equal(clone.map.get(clone.head),clone.head.next);assert.equal(clone.record.key00000,clone.head);
    let next=clone.head;for(let i=0;i<n;i++)next=next.next;assert.equal(next,clone.head);
    assert.equal(JSON.stringify(codec.encode(clone,fields)),packed);
    assert.ok(packed.length<8*1024*1024);assert.ok(encode<12000&&decode<12000,{encode,decode});
    console.log(JSON.stringify({s7:'large graph',objects:n,record:count,map:n,bytes:Buffer.byteLength(packed),encodeMs:Math.round(encode),decodeMs:Math.round(decode)}));
});
