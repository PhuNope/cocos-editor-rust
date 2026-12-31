// Windows-only preview delivery. Called by Windows MSVC CI after the workspace tests/build.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { lstat, mkdir, readdir, readFile, writeFile, copyFile } from 'node:fs/promises';
import { basename, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const target = 'x86_64-pc-windows-msvc';
const executable = 'cocos_editor_rs.exe';
const manifestName = 'BuildInfo.json';
const directories = ['data','extensions','sample-project','cocos-shared/engine-features',
    'tools/semantic-index','tools/serialization-runtime','tools/serialized-events','tools/shader-compilation'];
const excluded = new Set(['node_modules','target','dist','temp','build','library','local','.git','.idea','.vscode']);
const sharedScene = 'sample-project/assets/scenes/runtime-shared-mesh.scene';
const sampleSettings = 'sample-project/settings/project.json';
const required = [executable,'Run-Editor.cmd','Run-Shared-Mesh.cmd','README-Windows.txt','Native-Layout.json',
    'data/profile.json','tools/semantic-index/package.json','tools/semantic-index/package-lock.json',sharedScene,sampleSettings];
const hash = bytes => createHash('sha256').update(bytes).digest('hex');

function requirePe64(bytes) {
    assert.ok(bytes.length >= 64 && bytes.subarray(0,2).toString() === 'MZ', 'Expected Windows PE executable');
    const offset = bytes.readUInt32LE(60);
    assert.ok(offset >= 64 && offset + 26 <= bytes.length && bytes.subarray(offset,offset+4).equals(Buffer.from([80,69,0,0])),
        'Invalid PE header');
    const size = bytes.readUInt16LE(offset+20), flags = bytes.readUInt16LE(offset+22);
    assert.ok(size >= 2 && offset+24+size <= bytes.length, 'Truncated PE optional header');
    assert.ok(bytes.readUInt16LE(offset+4) === 0x8664 && bytes.readUInt16LE(offset+24) === 0x20b,
        'Expected Windows x64 PE32+ executable');
    assert.ok(flags & 2 && !(flags & 0x2000), 'Expected executable image, not a DLL');
}

async function regular(path) {
    assert.ok((await lstat(path)).isFile(), 'Expected regular file: '+basename(path));
}
async function tree(root, prefix = '', skip = false) {
    assert.ok((await lstat(root)).isDirectory(), 'Expected source directory: '+basename(root));
    const out = [];
    for (const e of await readdir(root,{withFileTypes:true})) {
        if (skip && (excluded.has(e.name) || e.name.endsWith('.tmp'))) continue;
        const rel = prefix ? prefix+'/'+e.name : e.name;
        const path = join(root,e.name);
        if (e.isDirectory()) out.push(...await tree(path,rel,skip));
        else {
            assert.ok(e.isFile(), 'Unexpected link or special file: '+rel);
            out.push({rel,path});
        }
    }
    return out.sort((a,b)=>a.rel < b.rel ? -1 : a.rel > b.rel ? 1 : 0);
}
async function inventory(root) {
    const out = [];
    for(const f of await tree(root)) {
        if(f.rel===manifestName) continue;
        const bytes=await readFile(f.path);
        out.push({path:f.rel,bytes:bytes.length,sha256:hash(bytes)});
    }
    return out;
}

export async function packageWindowsPreview({repo,exe,out,sha}) {
    repo=resolve(repo);exe=resolve(exe);out=resolve(out);
    assert.match(sha,/^[0-9a-f]{40}$/,'Exact source commit SHA required');
    await regular(exe); requirePe64(await readFile(exe));
    // Collect before creating output, including all expected source roots.
    const files=[];
    for(const dir of directories) files.push(...await tree(join(repo,dir),dir,true));
    const fixture=join(repo,'tests/fixtures/viewer-layout-v1.json'); await regular(fixture);
    await regular(join(repo,sharedScene));
    await regular(join(repo,sampleSettings));
    const settings = JSON.parse(await readFile(join(repo,sampleSettings),'utf8'));
    assert.ok(settings && typeof settings === 'object' && !Array.isArray(settings),'Expected sample project settings object');
    // Only the copied sample loses the developer-specific Engine checkout.
    settings.engine_path = '';
    await mkdir(out); // no overwrite, and caller supplies an existing parent
    for(const f of files) {
        const dst=join(out,f.rel);
        await mkdir(join(dst,'..'),{recursive:true});
        await copyFile(f.path,dst);
    }
    await copyFile(exe,join(out,executable));
    await copyFile(fixture,join(out,'Native-Layout.json'));
    await writeFile(join(out,sampleSettings),JSON.stringify(settings,null,2)+'\n');
    const launcher = args => [
        '@echo off','setlocal','pushd "%~dp0" || exit /b 1',
        '"%~dp0cocos_editor_rs.exe" --project "%~dp0sample-project"'+args+' %*',
        'set "RESULT=%ERRORLEVEL%"','popd','exit /b %RESULT%',''
    ].join('\r\n');
    await writeFile(join(out,'Run-Editor.cmd'),launcher(''),{flag:'wx'});
    await writeFile(join(out,'Run-Shared-Mesh.cmd'),
        launcher(' --scene "db://assets/scenes/runtime-shared-mesh.scene" --select "Left"'),{flag:'wx'});
    await writeFile(join(out,'README-Windows.txt'),[
        'Cocos Rust Editor - Windows x64 MSVC preview',
        'Commit: '+sha,
        'Extract the complete artifact into a writable folder. Double-click Run-Editor.cmd.',
        'Run-Shared-Mesh.cmd opens the Shared Crystals scene and selects Left for the layout/Camera V2 sample.',
        'The packaged sample has no developer-specific Engine path. Set your local Engine path explicitly.',
        'Check startup without a window: Run-Shared-Mesh.cmd --check-scene',
        'The sample project, assets, data, extensions, engine-features and host tooling are included.',
        'For a different project, open a terminal and use cocos_editor_rs.exe --project "D:\\MyProject".',
        'Managed Camera Play V2 requires the matching Engine checkout, Node and Chrome configured explicitly.',
        'Open scripts in your configured external IDE. The Animation panel edits scene-owned clips.',
        'For TS compilation, install the pinned dependencies in tools/semantic-index with npm ci --ignore-scripts --no-audit --no-fund.',
        'S4 Managed Graph requires the trusted semantic host. In PowerShell from the extracted preview folder:',
        '$env:COCOS_SEMANTIC_NODE = (Get-Command node).Source',
        '$env:COCOS_SEMANTIC_TOOL = (Resolve-Path tools/semantic-index/snapshot.cjs).Path',
        '$env:COCOS_SEMANTIC_TYPESCRIPT = (Resolve-Path tools/semantic-index/node_modules/typescript).Path',
        'Then run .\\Run-Editor.cmd from that same PowerShell session. Metadata runs only on explicit Inspector refresh.',

        'This is a debug preview artifact, not a tagged release, installer, account setup or a complete Engine package.',
        'BuildInfo.json lists exact SHA-256 and size for every packaged file.'
    ].join('\r\n')+'\r\n',{flag:'wx'});
    const manifest={version:1,commit:sha,target,configuration:'debug',files:await inventory(out)};
    await writeFile(join(out,manifestName),JSON.stringify(manifest,null,2)+'\n',{flag:'wx'});
    return verifyWindowsPreview(out);
}

export async function verifyWindowsPreview(root) {
    root=resolve(root);
    await regular(join(root,manifestName));
    const manifest=JSON.parse(await readFile(join(root,manifestName),'utf8'));
    assert.equal(manifest.version,1); assert.equal(manifest.target,target);
    assert.equal(manifest.configuration,'debug');assert.match(manifest.commit,/^[0-9a-f]{40}$/);
    await regular(join(root,executable));
    requirePe64(await readFile(join(root,executable)));
    const actual=await inventory(root);
    for(const name of required) assert.ok(actual.some(f=>f.path===name),'Missing packaged file: '+name);
    assert.deepEqual(manifest.files,actual,'Preview file inventory or hash mismatch');
    return manifest;
}

if (process.argv[1] && resolve(process.argv[1])===fileURLToPath(import.meta.url)) {
    if(process.argv[2]==='--verify' && process.argv.length===4) {
        const result=await verifyWindowsPreview(process.argv[3]);
        console.log('Verified Windows x64 package: '+result.commit+' ('+result.files.length+' files)');
    } else {
        assert.equal(process.argv.length,6,'Usage: node package-windows-preview.mjs <repo> <exe> <new-output-dir> <commit>');
        const [, , repo,exe,out,sha]=process.argv;
        const result=await packageWindowsPreview({repo,exe,out,sha});
        console.log('Packaged Windows x64 preview: '+result.commit+' ('+result.files.length+' files)');
    }
}
