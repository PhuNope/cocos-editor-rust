'use strict';
// Generates a real request using the pinned Engine planner, not a duplicate planner.
const fs=require('node:fs'),path=require('node:path'),{createHash}=require('node:crypto');
const [engine,root]=process.argv.slice(2);
const hash=b=>createHash('sha256').update(b).digest('hex');
const tools=path.join(engine,'scripts/shader-precompile');
const {createVulkanReflectionAdapter}=require(path.join(tools,'vulkan-reflection.cjs'));
const {extractEffectSource}=require(path.join(tools,'effect-source.cjs'));
const {planShaders}=require(path.join(tools,'shader-plan.cjs'));
const options={glslangValidator:'/usr/bin/glslangValidator',spirvCross:'/usr/bin/spirv-cross',cacheDirectory:path.join(root,'cache')};
const {cacheDirectory,...identity}=options,adapter=createVulkanReflectionAdapter(identity);
const effect=Buffer.from('CCEffect %{\n  techniques:\n  - passes:\n    - compute: kernel\n}%\nCCProgram kernel %{\n#version 450\nlayout(local_size_x=8,local_size_y=4,local_size_z=1) in;\nlayout(set=0,binding=1,std430) buffer Result { uint value[32]; } data;\nvoid main() { data.value[gl_LocalInvocationIndex]=gl_LocalInvocationIndex; }\n}%\n');
const program=extractEffectSource(effect).programs[0],bytes=Buffer.from(program.source),id=hash(bytes),effectHash=hash(effect);
const request={version:1,features:{version:1,target:'linux-vulkan',enable:['ui']},toolchainSha256:adapter.sha256,boot:[],onDemand:['dlc'],
    packages:[{id:'dlc',dependencies:[],variants:[{program:program.id,artifactSha256:id,kind:'compute',defines:{},requires:['ui']}]}]};
const planKey=planShaders(request).jobs[0].key;
const input={version:1,request,effectDescriptor:{package:'dlc',id:'fixture',sha256:effectHash,externals:[]},
    artifactManifest:{version:1,artifacts:[{sha256:id,bytes:bytes.length,dependencies:[]}]},
    sourceManifest:{version:1,sources:[{sha256:id,package:'dlc',id:program.id,kind:'program',includes:[]}]},
    pipelineManifest:{version:1,pipelines:[{technique:0,pass:0,pipeline:{package:'dlc',id:'compute',kind:'compute',
        stages:{compute:{planKey,entryPoint:'main'}},bindings:[{group:0,binding:1,kind:'storage-buffer',minBytes:128,visibility:['compute'],
            bufferLayout:[{name:'value',type:'u32',offset:0,arrayCount:32,arrayStride:4,matrixStride:null,rowMajor:false}]}]}}]}};
fs.mkdirSync(root);fs.mkdirSync(path.join(root,'sources'));
fs.writeFileSync(path.join(root,'sources',id),bytes);
fs.writeFileSync(path.join(root,'sources',effectHash),effect);
fs.writeFileSync(path.join(root,'request.json'),JSON.stringify(input));
fs.writeFileSync(path.join(root,'host.json'),JSON.stringify({version:1,...options}));

const uuid='60f7195c-ec2a-45eb-ba94-8955f60e81d0';
const catalog={version:1,request:{...request,packages:request.packages.map(p=>({...p,variants:[]}))},
    catalog:{version:1,effects:[{uuid,descriptor:input.effectDescriptor,requires:['ui'],defaults:{}}],
        materials:[],retained:[{package:'dlc',id:'runtime',effectUuid:uuid,technique:0,defines:[{}]}]},
    chunkCatalog:{version:1,chunks:[]}};
fs.writeFileSync(path.join(root,'catalog.json'),JSON.stringify(catalog));

// Independent graphics fixture for opt-in dynamic UI mask preparation.
const maskEffect=Buffer.from('CCEffect %{\n  techniques:\n  - passes:\n    - vert: mask-v:main\n      frag: mask-f:main\n      depthStencilState: { depthTest: false, depthWrite: false }\n}%\nCCProgram mask-v %{\n#version 450\nvoid main() { gl_Position=vec4(0.0,0.0,0.0,1.0); }\n}%\nCCProgram mask-f %{\n#version 450\nlayout(location=0) out vec4 color;\nvoid main() { color=vec4(1.0); }\n}%\n');
const maskHash=hash(maskEffect);
fs.writeFileSync(path.join(root,'sources',maskHash),maskEffect);
fs.writeFileSync(path.join(root,'mask-catalog.json'),JSON.stringify({...catalog,
    catalog:{...catalog.catalog,effects:[{uuid,descriptor:{package:'dlc',id:'mask',sha256:maskHash,externals:[]},
        requires:['ui'],defaults:{}}]}}));


// Explicit host-side vertex interface policy for the pinned builtin Sprite.
// Use the Engine's own effect extractor so the policy keys match source hashes.
const sprite=extractEffectSource(fs.readFileSync(path.join(engine,'editor/assets/effects/for2d/builtin-sprite.effect')));
const stage=name=>sprite.programs.find(p=>p.id===name).sha256;
const loc=(direction,name,location)=>({direction,name,location});
fs.writeFileSync(path.join(root,'sprite-host.json'),JSON.stringify({version:1,...options,cocosLayouts:[
    {root:stage('sprite-vs'),role:'vertex',locations:[loc('in','a_position',0),loc('in','a_texCoord',1),
        loc('in','a_color',2),loc('out','color',0),loc('out','uv0',1)]},
    {root:stage('sprite-fs'),role:'fragment',locations:[loc('in','color',0),loc('in','uv0',1)]}
]}));
