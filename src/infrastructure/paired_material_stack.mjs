// Evaluated by the Rust fixture in the paired Engine's managed-game directory.
import assert from 'node:assert/strict';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { stageGame } from './stage.mjs';
import { STACK_PROFILE } from './sprite-source.mjs';
import { projectFeatures, bindProjects } from './sprite-layout.mjs';
import { verifyMaterial } from './sprite-material.mjs';
import { spriteEventCatalog } from './sprite-events.mjs';

assert.deepEqual(spriteEventCatalog(), JSON.parse(process.argv[2]));
const root = process.argv[1];
const assets = join(root, 'assets');
await mkdir(assets);
// The module compiler is outside the packet contract under test.
await stageGame({
    profile: STACK_PROFILE, assets, width: 960, height: 540,
    scenePath: join(root, 'scene.json'), materialPath: join(root, 'sprite-material.json'),
    spritePath: join(root, 'sprite.rgba'),
}, async ({ out }) => {
    await writeFile(join(out, 'cc.js'), '// test entry');
    return { exports: { cc: 'cc.js' } };
});
const files = new Map();
for (const name of ['scene.json', 'sprite-material.json', 'sprite-pass.json', 'sprite.rgba']) {
    const bytes = await readFile(join(assets, name));
    if (name !== 'sprite-pass.json') assert.deepEqual(bytes, await readFile(join(root, name)));
    files.set('/' + name, bytes);
}
const asset = JSON.parse(files.get('/scene.json'))[0];
verifyMaterial(files, projectFeatures(asset));
const passes = bindProjects(asset, JSON.parse(files.get('/sprite-pass.json')));
assert.deepEqual(passes.map(p => [p.passIndex, p.samplers.length]), [[0, 0], [1, 2]]);
assert.notEqual(passes[0].uuid, passes[1].uuid);
