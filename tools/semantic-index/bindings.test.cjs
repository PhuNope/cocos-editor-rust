'use strict';
const test=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const os=require('node:os');
const {spawnSync}=require('node:child_process');
const ts=require(process.env.TYPESCRIPT_MODULE||'typescript');
const {analyze}=require('./index.cjs');
const {generateBindings}=require('./generate.cjs');
const runtime=process.env.SHARED_RUNTIME_DIR||path.resolve(__dirname,'../../cocos-shared/engine-features');
const output='temp/generated/serialization-bindings.ts';
function compile(config){
    const parsed=ts.getParsedCommandLineOfConfigFile(config,{}, {...ts.sys,onUnRecoverableConfigFileDiagnostic:d=>{throw Error(ts.flattenDiagnosticMessageText(d.messageText,'\n'))}});
    const program=ts.createProgram(parsed.fileNames,parsed.options);
    const result=program.emit();
    const errors=[...ts.getPreEmitDiagnostics(program),...result.diagnostics].filter(d=>d.category===ts.DiagnosticCategory.Error);
    assert.equal(errors.length,0,errors.map(d=>ts.flattenDiagnosticMessageText(d.messageText,'\n')).join('\n'));
    assert.equal(result.emitSkipped,false);
}
function fixture(t){
    const temp=fs.mkdtempSync(path.join(os.tmpdir(),'cocos-bindings-'));t.after(()=>fs.rmSync(temp,{recursive:true,force:true}));
    const root=path.join(temp,'project'), engine=path.join(temp,'engine');
    const write=(base,name,body)=>{const p=path.join(base,name);fs.mkdirSync(path.dirname(p),{recursive:true});fs.writeFileSync(p,body);return p;};
    for(const name of ['ManagedGraph.ts','ExternalReference.ts','SerializableMap.ts','SerializationMetadata.ts','ManagedNativeRuntime.ts','ManagedWireGuard.ts','ManagedEventRuntime.ts','CallableRegistry.ts','SerializableEvent.ts'])write(engine,name,fs.readFileSync(path.join(runtime,name),'utf8'));
    write(engine,'index.ts',`export * from './ManagedGraph'; export * from './ManagedNativeRuntime'; export * from './ExternalReference'; export const registeredInterfaces: Record<string,string[]> = {}; export function registerInterfaces(map: Record<string,string[]>):void { Object.assign(registeredInterfaces,map); } export * from './SerializableMap'; export * from './SerializationMetadata'; export interface ISerializable {} export class Component {} export namespace _decorator { export function ccclass(id:string):ClassDecorator{return ()=>{}} export function property(target:object,key:string|symbol):void; export function property():PropertyDecorator; export function property(options:unknown):PropertyDecorator; export function property(...args:unknown[]):void|PropertyDecorator {if(args.length<2)return ()=>{};} }`);
    const options={strict:true,experimentalDecorators:true,target:'ES2015',module:'commonjs',moduleResolution:'node',types:[]};
    compile(write(engine,'tsconfig.json',JSON.stringify({compilerOptions:{...options,declaration:true,outDir:path.join(root,'node_modules/cc')},include:['*.ts']})));
    const config=write(root,'tsconfig.json',JSON.stringify({compilerOptions:{...options,rootDir:'.',outDir:'dist'},include:['assets/**/*.ts','temp/generated/*.ts']}));
    const source=`import { _decorator, Component, ISerializable, SerializeReference, SerializeRecord, SerializeMap, SerializableMap } from 'cc';
const {ccclass,property}= _decorator;
export interface IAttack { attack():void; }
@ccclass('Base') export abstract class Base implements ISerializable, IAttack { @property power=20; abstract attack():void; }
@ccclass('Attack') export class Attack extends Base { @property() speed=3; attack(){} }
@ccclass('Stats') export class Stats implements ISerializable { @_decorator.property hp=100; @SerializeReference() strategy:IAttack|null=null; }
@ccclass('HostBase') export class HostBase extends Component { @SerializeReference() primary:IAttack|null=null; }
@ccclass('Enemy') export class Enemy extends HostBase { @SerializeRecord() stats:Record<string,Stats>={}; @SerializeMap() weights=new SerializableMap<IAttack,number>(); }
`;
    const game=write(root,'assets/game.ts',source);
    return {root,config,game,source,write:(name,body)=>write(root,name,body)};
}
test('generated TypeScript imports real shared runtime constructors and roundtrips authored fields',t=>{
    const f=fixture(t), index=analyze(ts,f.config,{}, {bindings:true});
    const generated=generateBindings(index,output);
    assert.equal(generated,generateBindings(analyze(ts,f.config,index.ids,{bindings:true}),output));
    f.write(output,generated);compile(f.config);
    const {managedBindings,hostSchemas}=require(path.join(f.root,'dist/temp/generated/serialization-bindings.js'));
    const {Attack,Stats,Enemy}=require(path.join(f.root,'dist/assets/game.js'));
    const {ManagedGraphCodec}=require(path.join(f.root,'node_modules/cc'));
    assert.deepEqual(managedBindings.map(b=>b.classId),['Attack','Stats']);
    assert.deepEqual(Object.keys(managedBindings[0].fields),['power','speed']);
    const h=new Enemy();h.primary=new Attack();h.primary.power=77;h.primary.speed=9;h.stats.fire=new Stats();h.stats.fire.hp=42;h.stats.fire.strategy=h.primary;h.weights.set(h.primary,8);
    const schema=hostSchemas.get('Enemy'),codec=new ManagedGraphCodec(managedBindings);
    const clone=codec.decode(JSON.parse(JSON.stringify(codec.encode(h,schema))),()=>new Enemy(),schema);
    assert.ok(clone.primary instanceof Attack);assert.equal(clone.primary.power,77);assert.equal(clone.primary.speed,9);assert.ok(clone.stats.fire instanceof Stats);assert.equal(clone.stats.fire.hp,42);assert.equal(clone.stats.fire.strategy,clone.primary);assert.equal(clone.weights.get(clone.primary),8);assert.notEqual(clone.primary,h.primary);
    // CI's Rust acceptance consumes exactly the strict metadata used above.
    if(process.env.COCOS_SEMANTIC_FIXTURE) fs.writeFileSync(process.env.COCOS_SEMANTIC_FIXTURE,JSON.stringify(index,null,2)+'\n',{flag:'wx'});
    if(process.env.COCOS_SEMANTIC_PROJECT) {
        const destination=process.env.COCOS_SEMANTIC_PROJECT;
        fs.mkdirSync(destination); // exclusive: never consume an old project
        fs.cpSync(f.root,destination,{recursive:true,force:false,errorOnExist:true});
    }
});
test('strict binding generation fails on unsupported arguments, field shadowing and nonexported constructors',t=>{
    const f=fixture(t);
    const cases=[
        [f.source.replace('@property power=20','@property({}) power=20'),/Explicit decorator arguments/],
        [f.source.replace('@property() speed=3','power=99; @property() speed=3'),/Serialized field override/],
        [f.source.replace('export class Attack','class Attack'),/named exported class/],
        [f.source.replace('@property() speed=3','@property() get speed(){return 3}'),/Unsupported or conflicting/],
        [f.source.replace('@_decorator.property hp=100','@_decorator.property hp=new Date()'),/Unsupported serialization type/]
    ];
    for(const [source,error] of cases){fs.writeFileSync(f.game,source);assert.throws(()=>analyze(ts,f.config,{}, {bindings:true}),error);}
});
test('CLI persists IDs, deterministic output, refuses overwrites and leaves old output on failure',t=>{
    const f=fixture(t), ids=path.join(f.root,'settings/interface-ids.json');
    const out=path.join(f.root,output), run=()=>spawnSync(process.execPath,[path.join(__dirname,'generate.cjs'),f.config,ids,require.resolve(process.env.TYPESCRIPT_MODULE||'typescript')],{encoding:'utf8'});
    f.write(output,'// user file\n');assert.notEqual(run().status,0);assert.equal(fs.readFileSync(out,'utf8'),'// user file\n');fs.unlinkSync(out);
    let r=run();assert.equal(r.status,0,r.stderr);const before=fs.readFileSync(out,'utf8'),mapping=fs.readFileSync(ids,'utf8');r=run();assert.equal(r.status,0,r.stderr);assert.equal(fs.readFileSync(out,'utf8'),before);assert.equal(fs.readFileSync(ids,'utf8'),mapping);
    fs.writeFileSync(f.game,f.source.replace('@property power=20','@property({}) power=20'));assert.notEqual(run().status,0);assert.equal(fs.readFileSync(out,'utf8'),before);assert.equal(fs.readFileSync(ids,'utf8'),mapping);
    fs.writeFileSync(f.game,f.source.replace('export class Attack','export class Strike'));r=run();assert.equal(r.status,0,r.stderr);assert.match(fs.readFileSync(out,'utf8'),/import \{ Strike as Class0/);assert.equal(fs.readFileSync(ids,'utf8'),mapping);compile(f.config);
});

test('staged snapshot CLI never publishes source and rejects stale or failed output',t=>{
    const f=fixture(t), ids=path.join(f.root,'settings/interface-ids.json');
    const stage=()=>fs.mkdtempSync(path.join(path.dirname(f.root),'snapshot-'));
    const run=dir=>spawnSync(process.execPath,[path.join(__dirname,'snapshot.cjs'),f.config,ids,dir,require.resolve(process.env.TYPESCRIPT_MODULE||'typescript')],{encoding:'utf8'});
    const first=stage();let r=run(first);assert.equal(r.status,0,r.stderr);
    const metadata=fs.readFileSync(path.join(first,'index.json'),'utf8'), source=fs.readFileSync(path.join(first,'bindings.ts.txt'),'utf8'), mapping=fs.readFileSync(ids,'utf8');
    assert.equal(JSON.parse(metadata).bindingReady,true);assert.equal(source,generateBindings(JSON.parse(metadata),output));
    assert.equal(fs.existsSync(path.join(f.root,output)),false);
    const receipt=JSON.parse(fs.readFileSync(path.join(first,'toolchain.json'),'utf8'));
    assert.equal(receipt.typescriptVersion,'5.8.3');assert.equal(receipt.profile,'semantic-v1');
    assert.equal(receipt.artifacts.length,9);
    const second=stage();r=run(second);assert.equal(r.status,0,r.stderr);
    assert.equal(fs.readFileSync(path.join(second,'index.json'),'utf8'),metadata);assert.equal(fs.readFileSync(path.join(second,'bindings.ts.txt'),'utf8'),source);
    assert.notEqual(run(first).status,0);assert.equal(fs.readFileSync(path.join(first,'index.json'),'utf8'),metadata);
    fs.writeFileSync(f.game,f.source.replace('@property power=20','@property({}) power=20'));
    const failed=stage();assert.notEqual(run(failed).status,0);assert.deepEqual(fs.readdirSync(failed),[]);assert.equal(fs.readFileSync(ids,'utf8'),mapping);
});

test('fingerprint covers compiler source, declaration, config, root lock and resolution changes',t=>{
    const f=fixture(t), ids=path.join(f.root,'settings/interface-ids.json');
    fs.mkdirSync(path.dirname(ids),{recursive:true});
    const stage=()=>fs.mkdtempSync(path.join(path.dirname(f.root),'fingerprint-'));
    const run=(check=false)=>{
        const dir=stage(), args=[path.join(__dirname,'snapshot.cjs'),f.config,ids,dir,require.resolve(process.env.TYPESCRIPT_MODULE||'typescript')];
        if(check)args.push('--check');
        const r=spawnSync(process.execPath,args,{encoding:'utf8'});
        assert.equal(r.status,0,r.stderr);
        const fingerprint=fs.readFileSync(path.join(dir,'fingerprint.txt'),'utf8').trim();
        assert.match(fingerprint,/^[0-9a-f]{64}$/);
        return fingerprint;
    };
    run();const baseline=run(), mapping=fs.readFileSync(ids,'utf8');
    assert.equal(run(true),baseline);
    function changes(file,replacement){
        const before=fs.existsSync(file)?fs.readFileSync(file):null;
        fs.writeFileSync(file,replacement);
        assert.notEqual(run(true),baseline);
        if(before===null)fs.unlinkSync(file);else fs.writeFileSync(file,before);
        assert.equal(run(true),baseline);
    }
    changes(f.game,f.source+'\n// implementation changed\n');
    const cc=path.join(f.root,'node_modules/cc/index.d.ts');
    changes(cc,fs.readFileSync(cc,'utf8')+'\n// declaration changed\n');
    changes(f.config,fs.readFileSync(f.config,'utf8')+'\n');
    changes(path.join(f.root,'package-lock.json'),'{"lockfileVersion":3}');
    changes(path.join(f.root,'assets/new-file.ts'),'export const value=1;');
    assert.equal(fs.readFileSync(ids,'utf8'),mapping);
    assert.equal(fs.existsSync(path.join(f.root,output)),false);
});
test('input observer rejects a changed read or missing resolution probe before completion',()=>{
    const {observeInputs}=require('./fingerprint.cjs');
    let source='a', exists=false;
    const fake={version:'5.8.3',sys:{readFile:()=>source,fileExists:()=>exists}};
    const read=observeInputs(fake);
    read.sys.readFile('source.ts');source='b';
    assert.throws(()=>read.finish({}),/inputs changed/);
    const probe=observeInputs(fake);
    probe.sys.fileExists('new.ts');exists=true;
    assert.throws(()=>probe.finish({}),/inputs changed/);
    const repeated=observeInputs(fake);
    repeated.sys.readFile('source.ts');source='c';repeated.sys.readFile('source.ts');
    assert.throws(()=>repeated.finish({}),/inputs changed/);
});

test('strict semantic analyzer feeds persistent component registry with inherited interface identity',t=>{
    const {generateInterfaceRegistry}=require('./interface-registry.cjs');
    const f=fixture(t);
    fs.writeFileSync(f.game,f.source+[
        '',
        "@ccclass('CombatBase') export abstract class CombatBase extends Component implements IAttack { abstract attack():void; }",
        "@ccclass('CombatChild') export class CombatChild extends CombatBase { attack(){} }",
        'export interface IUnused { unused():void; }',
        '',
    ].join('\n'));
    const index=analyze(ts,f.config,{}, {bindings:true});
    const attack=index.ids['assets/game.ts#IAttack'], unused=index.ids['assets/game.ts#IUnused'];
    const result=generateInterfaceRegistry(index,[attack,unused]);
    assert.deepEqual(result.implementations[attack],['CombatBase','CombatChild']);
    assert.deepEqual(result.implementations[unused],[]);
    assert.deepEqual(result.componentModules,['assets/game.ts']);
    assert.deepEqual(generateInterfaceRegistry(analyze(ts,f.config,index.ids,{bindings:true}),[attack,unused]),result);
});

test('generated bootstrap compiles with actual shared codec and initializes before authored class evaluation',async t=>{
    const {generateRuntimeBootstrap}=require('./runtime-bootstrap.cjs');
    const f=fixture(t);
    fs.writeFileSync(f.game, f.source + '\nimport { registeredInterfaces } from "cc";\nif (!Object.keys(registeredInterfaces).length) throw Error("Registry not initialized");\n');
    const index=analyze(ts,f.config,{}, {bindings:true});
    f.write(output,generateBindings(index,output));
    const generated=generateRuntimeBootstrap(index,[index.ids['assets/game.ts#IAttack']]);
    for(const file of generated.files) f.write(file.id,file.source);
    compile(f.config);
    const {initializeGeneratedRuntime,initializeNativeManagedRuntime}=require(path.join(f.root,'dist/temp/generated/runtime-bootstrap.js'));
    const first=initializeGeneratedRuntime();
    assert.equal(first,initializeGeneratedRuntime());
    const ready=await first;
    const native=initializeNativeManagedRuntime();assert.equal(native,initializeNativeManagedRuntime());await native;
    const {Attack,Enemy}=require(path.join(f.root,'dist/assets/game.js'));
    const host=new Enemy();
    host.primary=new Attack();host.primary.power=42;host.weights.set(host.primary,7);
    const schema=ready.hostSchemas.get('Enemy'),codec=ready.createCodec();
    const clone=codec.decode(JSON.parse(JSON.stringify(codec.encode(host,schema))),()=>new Enemy(),schema);
    assert.ok(clone.primary instanceof Attack);assert.equal(clone.primary.power,42);
    assert.equal(clone.weights.get(clone.primary),7);
});
