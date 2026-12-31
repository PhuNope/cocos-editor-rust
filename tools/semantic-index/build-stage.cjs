'use strict';
const fs = require('node:fs');
const path = require('node:path');
const { createHash } = require('node:crypto');
const MAX_JSON = 8 * 1024 * 1024;
const MAX_BUNDLE = 32 * 1024 * 1024;
const ID = /^if_[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const hash = data => createHash('sha256').update(data).digest('hex');
const plain = value => !!value && typeof value === 'object' && !Array.isArray(value);
function idsValid(ids) {
    return plain(ids) && Object.entries(ids).every(([key,id])=>key && typeof id === 'string' && ID.test(id)) &&
        new Set(Object.values(ids)).size === Object.keys(ids).length;
}
function list(value, max) {
    return Array.isArray(value) && value.length <= max && value.every(s=>typeof s === 'string' && s.length > 0);
}
function readRequest(file) {
    if (!fs.lstatSync(file).isFile() || fs.statSync(file).size > MAX_JSON) throw Error('Invalid build request file');
    const raw = fs.readFileSync(file);
    if (raw.length > MAX_JSON) throw Error('Build request exceeds size limit');
    const request = JSON.parse(raw.toString('utf8'));
    if (!plain(request) || Object.keys(request).some(k=>!['version','target','projectRoot','entries','previousIds','options'].includes(k)) ||
        request.version !== 1 || request.target !== 'web' || typeof request.projectRoot !== 'string' || !path.isAbsolute(request.projectRoot) ||
        !list(request.entries,2048) || (!request.entries.length&&!(request.options?.nativeEvents&&request.options?.discovery?.length)) || !idsValid(request.previousIds) || !plain(request.options) ||
        Object.keys(request.options).some(k=>!['declarations','defines','nativeEvents','discovery'].includes(k)) ||
        !list(request.options.declarations ?? [],256) || !list(request.options.defines ?? [],256) || (request.options.nativeEvents!==undefined&&typeof request.options.nativeEvents!=='boolean') || !list(request.options.discovery??[],2048) || (!request.options.nativeEvents&&(request.options.discovery??[]).length)) throw Error('Invalid Web build request v1');
    return {request,raw};
}
function inside(root, file) {
    const rel = path.relative(root,file);
    return !rel || (rel !== '..' && !rel.startsWith('..'+path.sep) && !path.isAbsolute(rel));
}
function emptyStage(stage) {
    if (!fs.lstatSync(stage).isDirectory() || fs.readdirSync(stage).length) throw Error('Fresh empty build stage required');
}
function json(value) {
    const data = Buffer.from(JSON.stringify(value,null,2)+'\n');
    if (data.length > MAX_JSON) throw Error('Build JSON artifact exceeds size limit');
    return data;
}

// The trusted host owns the stage, process lifetime, ID persistence and final
// publication. Only a successful exit plus manifest permits accepting output.
async function stageWebCompilation(requestFile, stage, compile) {
    const {request,raw} = readRequest(requestFile);
    const root = fs.realpathSync(request.projectRoot);
    if (!fs.statSync(root).isDirectory()) throw Error('Project root must be a directory');
    emptyStage(stage);
    stage = fs.realpathSync(stage);
    if (inside(root,stage) || inside(stage,root)) throw Error('Build stage must be outside project root');
    requestFile = fs.realpathSync(requestFile);
    if (inside(stage,requestFile)) throw Error('Build request must be outside stage');
    const {result,revalidate} = await compile(root,request.entries,structuredClone(request.previousIds),request.options);
    if (result.version !== 1 || result.target !== 'web' || result.format !== 'esm' || result.esbuild !== '0.25.12' ||
        result.toolchain?.profile !== 'web-generated-v1' || result.toolchain?.typescriptVersion!=='5.8.3' || result.toolchain?.esbuildVersion!=='0.25.12' ||
        typeof result.code !== 'string' || typeof result.sourceMap !== 'string' || !/^[0-9a-f]{64}$/.test(result.fingerprint) ||
        result.index?.version !== 3 || result.index.bindingReady !== true || !idsValid(result.index.ids) ||
        Object.entries(request.previousIds).some(([key,id])=>!Object.hasOwn(result.index.ids,key)||result.index.ids[key]!==id)) throw Error('Invalid compilation result or changed persistent IDs');
    const code = Buffer.from(result.code), map = Buffer.from(result.sourceMap);
    if (code.length + map.length > MAX_BUNDLE) throw Error('Build bundle exceeds size limit');
    const artifacts = new Map([
        ['bundle.mjs',code], ['bundle.mjs.map',map], ['index.json',json(result.index)],
        ['ids.json',json(result.index.ids)], ['report.json',json({version:1,target:result.target,format:result.format,
            esbuild:result.esbuild,toolchain:result.toolchain,entries:result.entries,graph:result.graph,typecheck:result.typecheck,
            preparation:result.preparation,lowering:result.lowering,externalImports:result.externalImports,...(result.nativeEvents?{nativeEvents:true,optimized:result.optimized}:{})})],
    ]);
    const manifest = json({version:1,target:'web',requestSha256:hash(raw),fingerprint:result.fingerprint,
        artifacts:[...artifacts].map(([name,data])=>({name,bytes:data.length,sha256:hash(data)}))});
    const written = [];
    function write(name,data) {
        const file = path.join(stage,name);
        const fd = fs.openSync(file,'wx');
        written.push(file);
        try { fs.writeFileSync(fd,data); } finally { fs.closeSync(fd); }
    }
    emptyStage(stage);
    try {
        for (const [name,data] of artifacts) write(name,data);
        if (revalidate() !== result.fingerprint || !fs.readFileSync(requestFile).equals(raw)) throw Error('Build inputs changed before staging completion');
        write('manifest.json',manifest); // commit marker, always last
    } catch (error) {
        for (const file of written.reverse()) { try { fs.unlinkSync(file); } catch { /* host discards failed stage */ } }
        throw error;
    }
}
async function main() {
    const args = process.argv.slice(2);
    if (args.length !== 2 || args.some(a=>!path.isAbsolute(a))) throw Error('Usage: node build-stage.cjs <absolute-request.json> <absolute-empty-stage>');
    const ts = require('typescript'), esbuild = require('esbuild');
    const {compileAnalyzedWeb} = require('./module-bundler.cjs');
    await stageWebCompilation(args[0],args[1],(root,entries,previous,options)=>compileAnalyzedWeb(ts,esbuild,root,entries,previous,options,ts.sys));
}
module.exports = {stageWebCompilation};
if (require.main === module) main().catch(error=>{console.error(error.message);process.exitCode=1;});
