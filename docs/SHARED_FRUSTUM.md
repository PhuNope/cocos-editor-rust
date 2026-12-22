# CRP2h · Shared Mesh culling and re-entry

Open `sample-project/assets/scenes/runtime-shared-mesh.scene`. The three
renderers reference one Mesh. Left and Right also share a blue Material.
Center uses jade. The orthographic Camera looks down −Z from z = 100.

## Paired check and interactive viewer

Use the matching Engine and Editor checkouts, Rust 1.100.1, Node 22.16.0
and Chromium with WebGL2. Run from the Editor root on Linux.

```sh
export COCOS_MANAGED_GAME_ENGINE="$(realpath ../cc-engine-custom)"
export COCOS_MANAGED_GAME_NODE="$(command -v node)"
export COCOS_TEST_CHROME="$(command -v google-chrome)"
(cd "$COCOS_MANAGED_GAME_ENGINE" && npm ci --ignore-scripts --no-audit --no-fund && npm run build:debug-infos)
export COCOS_FRUSTUM_DEMO_DIR="$(mktemp -d)/frustum"
cargo test --locked --lib --features eframe/x11 actual_shared_frustum_reentry -- --ignored
node "$COCOS_FRUSTUM_DEMO_DIR/serve-frustum.mjs"
```

The export directory must be new. Omit COCOS_FRUSTUM_DEMO_DIR for a test-only run.
Open the printed loopback URL. Select **Sát mép** to see a fragment of
Right at the right border. Try **Ẩn cả ba** then **Quay lại**. The controls
change transforms on a separate page without editing the scene on disk.

| Mode | Position change | Submitted owners | Draws | Triangles |
| --- | --- | --- | ---: | ---: |
| home | Original | Left, Center, Right | 3 | 51 |
| edge | Right origin 0.5 units beyond right plane | Left, Center, Right | 3 | 51 |
| outside | Right origin 6 units beyond right plane | Left, Center | 2 | 34 |
| behind | Right at z = 104 | Left, Center | 2 | 34 |
| far | Right at z = −920 | Left, Center | 2 | 34 |
| empty | All outside lateral planes | None | 0 | 0 |
| back | Original | Left, Center, Right | 3 | 51 |

The paired test checks the initial and live PNGs against the Rust-staged
game before opening the developer page. Each subsequent render checks
primary command buffer submissions by InputAssembler, queue counters and
RGB at x = −7, 0, 7 and 0.4 units inside the right plane. The edge sample
must be blue only in edge mode. All samples must show the clear color in
empty mode. Draw order is immaterial here.

All nodes and renderers must stay active. Compare each owner's Mesh,
Material, model, InputAssembler, vertex and index buffers and WebGL handles
against the original references and check both handles with gl.isBuffer.
This detects replacement across sampled frames. It does not measure
temporary allocations or GPU uploads into an existing buffer.

Scope is Builtin orthographic WebGL2 under Chromium with software rendering.
The game entry, meshV2 schema and production rendering path are unchanged.
