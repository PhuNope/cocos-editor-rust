'use strict';
const test=require('node:test'), assert=require('node:assert/strict');
const {installNativeManagedRuntime,hydrateNativeManagedOwners,getNativeManagedScriptable,validateNativeManagedHeader,captureNativeManagedClone}=require('./dist/ManagedNativeRuntime');
const ref={kind:'managed-reference',classId:'Attack'};
const ext=(kind,classId)=>({kind:'external-reference',referenceKind:kind,classId});
let allocations=0,configConstructors=0;
class Attack{constructor(){allocations++;}onAfterDeserialize(){assert.equal(this.next.next,this);this.after=(this.after||0)+1;}}
class Config{constructor(){configConstructors++;}onAfterDeserialize(){assert.equal(this.a,this.b);this.after=(this.after||0)+1;}}
class NativeAsset{constructor(uuid){this.uuid=uuid;}}
class NativeNode{}
class NativeComponent{constructor(node){this.node=node;}}
class Carrier extends NativeAsset{}
class Host extends NativeComponent{onAfterDeserialize(){assert.equal(this.a,this.b);assert.equal(this.map.get(this.targetNode),this.target);assert.equal(this.config.a,this.config.b);if(this.failAfter)throw Error("host callback rejected");this.after=(this.after||0)+1;}}
const bindings=[{classId:'Attack',ctor:Attack,fields:{damage:{kind:'number'},next:ref}}];
const schemas=new Map([['Host',{a:ref,b:ref,record:{kind:'record',key:{kind:'string'},value:ref,partial:false},map:{kind:'map',key:ext('node','cc.Node'),value:ext('component','cc.Component')},targetNode:ext('node','cc.Node'),target:ext('component','cc.Component'),config:ext('scriptable','Config'),icon:ext('asset','cc.Asset')}],
    ['Config',{a:ref,b:ref}]]);
const classes=new Map([['Host',Host],['Config',Config],['cc.Node',NativeNode],['cc.Component',NativeComponent],['cc.Asset',NativeAsset]]);
const port={classForId:id=>classes.get(id),isScriptableCarrier:v=>v instanceof Carrier,
    isKind:(v,k)=>k==='node'?v instanceof NativeNode:k==='component'?v instanceof NativeComponent:k==='scriptable'?v instanceof Carrier:v instanceof NativeAsset&&!(v instanceof Carrier),
    assetUuid:v=>v.uuid,isDefaultAsset:v=>v.default===true};
const managed=id=>({t:'managed_ref',v:id});
const external=(kind,id)=>({t:'external_ref',v:{kind,id}});
const table=()=>({r1:{type_id:'Attack',schema_version:1,fields:{damage:{t:'int',v:11},next:managed('r2')}},r2:{type_id:'Attack',schema_version:1,fields:{damage:{t:'int',v:22},next:managed('r1')}}});
function envelope(host,scope,props,refs){return JSON.stringify({version:1,host,runtimeClass:host,scope,document:{serialization_version:1,props,managed_objects:table()},references:refs});}
function config(){const c=new Carrier('so');c._managedGraphReferences=[];c._managedGraphDocument=envelope('Config','asset',{a:managed('r1'),b:managed('r1')},[]);return c;}
function owner(n,target,so,asset){const h=new Host(n);h._managedGraphReferences=[n,target,so,asset];h._managedGraphDocument=envelope('Host','scene',{a:managed('r1'),b:managed('r1'),record:{t:'record',v:[{key:'test',value:managed('r2')}]},map:{t:'map',v:[{key:external('node','node:1'),value:external('component','component:2')}]},targetNode:external('node','node:1'),target:external('component','component:2'),config:external('scriptable','cfg'),icon:external('asset','icon')},[{kind:'node',id:'node:1'},{kind:'component',id:'component:2'},{kind:'scriptable',id:'cfg',runtimeUuid:'so'},{kind:'asset',id:'icon',runtimeUuid:'asset'}]);return h;}
test('S6 native carrier preflight, all host fields linked before callbacks, independent clones shared SO',()=>{
    const so=config(), asset=new NativeAsset('asset'), n=new NativeNode(), target=new NativeComponent(n);
    const a=owner(n,target,so,asset);
    assert.throws(()=>validateNativeManagedHeader(a,'Host'),/registry/);
    installNativeManagedRuntime(bindings,schemas);installNativeManagedRuntime(bindings,schemas);
    assert.throws(()=>installNativeManagedRuntime([...bindings],schemas),/already installed/);
    validateNativeManagedHeader(a,'Host');
    const n2=new NativeNode(),t2=new NativeComponent(n2),b=owner(n2,t2,so,asset);
    hydrateNativeManagedOwners([a,b],port);
    assert.equal(a.after,1);assert.equal(b.after,1);assert.notEqual(a.a,b.a);
    assert.equal(a.a.next.next,a.a);assert.equal(a.a.after,1);assert.equal(b.map.get(n2),t2);
    assert.equal(a.config,b.config);assert.equal(a.config,getNativeManagedScriptable(so,port));
    assert.equal(a.config.after,1);assert.equal(a.config.a.next.next,a.config.a);
    assert.equal(a.record.test,a.a.next);assert.equal(b.icon,asset);
    hydrateNativeManagedOwners([a,b],port);assert.equal(a.after,1);
    a.a.damage=77;
    const n3=new NativeNode(),t3=new NativeComponent(n3),c=owner(n3,t3,so,asset);
    captureNativeManagedClone(a,c);hydrateNativeManagedOwners([c],port);
    assert.equal(c.a.damage,77);assert.notEqual(c.a,a.a);assert.equal(c.map.get(n3),t3);assert.equal(c.config,a.config);
});
test('S6 missing external dependency / wrong UUID / bad managed key reject before managed allocation and lifecycle',()=>{
    const so=config(),n=new NativeNode(),target=new NativeComponent(n),asset=new NativeAsset('asset');
    for(const mutate of [h=>h._managedGraphReferences[3]=new NativeAsset('wrong'),
        h=>h._managedGraphReferences[3]=null,
        h=>{const v=JSON.parse(h._managedGraphDocument);v.document.props.a.v='r999';h._managedGraphDocument=JSON.stringify(v);}]){
        const a=owner(n,target,so,asset);mutate(a);const before=allocations;
        assert.throws(()=>hydrateNativeManagedOwners([a],port));assert.equal(allocations,before);assert.equal(a.after,undefined);assert.equal(a.a,undefined);
        assert.throws(()=>hydrateNativeManagedOwners([a],port));
    }
});

test('S7 native group strict header, no Scriptable constructor on invalid wire, rollback fields and poison on callback failure',()=>{
    const n=new NativeNode(),t=new NativeComponent(n),asset=new NativeAsset('asset');
    const so=config(),a=owner(n,t,so,asset);const before=configConstructors;
    const badHeader=owner(n,t,so,asset);badHeader._managedGraphDocument=badHeader._managedGraphDocument.replace('"version":1','"version":1,"version":1');
    assert.throws(()=>validateNativeManagedHeader(badHeader,'Host'),/duplicate/);
    const evil=JSON.parse(a._managedGraphDocument);evil.host='Config';a._managedGraphDocument=JSON.stringify(evil);
    assert.throws(()=>validateNativeManagedHeader(a,'Host'),/binding mismatch/);
    const invalid=owner(n,t,so,asset);const raw=JSON.parse(invalid._managedGraphDocument);raw.document.props.a.v='r404';invalid._managedGraphDocument=JSON.stringify(raw);
    assert.throws(()=>hydrateNativeManagedOwners([invalid],port));assert.equal(configConstructors,before);
    const good=owner(n,t,config(),asset),bad=owner(n,t,config(),asset);bad.failAfter=true;
    good.a='original good';bad.a='original bad';
    assert.throws(()=>hydrateNativeManagedOwners([good,bad],port),/host callback rejected/);
    assert.equal(good.a,'original good');assert.equal(bad.a,'original bad');assert.equal(good.b,undefined);assert.equal(bad.b,undefined);
    assert.throws(()=>hydrateNativeManagedOwners([good],port),/host callback rejected/);
});
