// Writes sample prefabs into the sample project: Slime (from the scene's Enemy node), Coin
// (from the Sun) and Big Slime, a Prefab Variant of Slime. Ids are prefab-local.
const fs = require('fs');
const app = process.argv[2];
const proj = app + '/sample-project/assets';
const scene = JSON.parse(fs.readFileSync(proj + '/scenes/main.scene', 'utf8'));
const nodes = Object.values(scene.nodes);
const byName = (n) => nodes.find((x) => x.name === n);

function uuidForUrl(url) {
  const M = (1n << 64n) - 1n;
  let h1 = 0xcbf29ce484222325n;
  let h2 = 0x84222325cbf29ce4n;
  for (const b of Buffer.from(url, 'utf8')) {
    h1 = ((h1 ^ BigInt(b)) * 0x100000001b3n) & M;
    h2 = ((h2 ^ BigInt(b)) * 0x1000193000001b3n) & M;
  }
  const hex = (v, n) => v.toString(16).padStart(n, '0');
  return `${hex(h1 >> 32n, 8)}-${hex((h1 >> 16n) & 0xffffn, 4)}-${hex(h1 & 0xffffn, 4)}-${hex(h2 >> 48n, 4)}-${hex(h2 & 0xffffffffffffn, 12)}`;
}

function prefabFrom(node, name, scale) {
  let next = 2;
  const root = JSON.parse(JSON.stringify(node));
  root.id = 1;
  root.name = name;
  root.parent = null;
  root.children = [];
  root.position = { x: 0, y: 0, z: 0 };
  if (scale) root.scale = { x: scale, y: scale, z: 1 };
  root.prefab = null;
  root.components = root.components.map((c) => ({ ...c, id: next++ }));
  return { __type__: 'prefab', root: 1, nodes: [root] };
}

fs.mkdirSync(proj + '/prefabs', { recursive: true });
const slime = prefabFrom(byName('Enemy'), 'Slime');
const coin = prefabFrom(byName('Sun'), 'Coin', 0.5);
fs.writeFileSync(proj + '/prefabs/Slime.prefab', JSON.stringify(slime, null, 2) + '\n');
fs.writeFileSync(proj + '/prefabs/Coin.prefab', JSON.stringify(coin, null, 2) + '\n');

// Big Slime: twice the size and darker; everything else follows Slime.
const slimeUrl = 'db://assets/prefabs/Slime.prefab';
const sprite = slime.nodes[0].components.find((c) => c.type_id === 'cc.Sprite');
const overrides = { nodes: { 1: { name: 'Big Slime', scale: { x: 2, y: 2, z: 1 } } } };
if (sprite) {
  overrides.nodes[1].components = [{ type: 'cc.Sprite', nth: 0, props: { color: { t: 'color', v: { r: 120, g: 60, b: 160, a: 255 } } } }];
}
const variant = { __type__: 'prefab-variant', base: uuidForUrl(slimeUrl), base_url: slimeUrl, overrides };
fs.writeFileSync(proj + '/prefabs/Big Slime.prefab', JSON.stringify(variant, null, 2) + '\n');
console.log('prefabs written; Slime components:', slime.nodes[0].components.map((c) => c.type_id).join(', '), '| Coin:', coin.nodes[0].components.map((c) => c.type_id).join(', '));
