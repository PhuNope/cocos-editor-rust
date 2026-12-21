# CRP2g · Shared mesh depth and submission order

Open `sample-project/assets/scenes/runtime-opaque-depth.scene` in the Editor.
Blue and Jade share crystal.mesh and use crystal.mtl and jade.mtl, respectively.
With the Camera at z = 100, Blue at (−1.2, 0, 4) is closer than Jade at
(1.2, 0, −4). Their front faces overlap at the center of the viewport.

## Paired check and interactive viewer

Use the matching Engine and Editor checkouts, Rust 1.100.1, Node 22.16.0
and Chromium with WebGL2. Run from the Editor root on Linux.

```sh
export COCOS_MANAGED_GAME_ENGINE="$(realpath ../cc-engine-custom)"
export COCOS_MANAGED_GAME_NODE="$(command -v node)"
export COCOS_TEST_CHROME="$(command -v google-chrome)"
(cd "$COCOS_MANAGED_GAME_ENGINE" && npm ci --ignore-scripts --no-audit --no-fund && npm run build:debug-infos)
export COCOS_DEPTH_DEMO_DIR="$(mktemp -d)/depth"
cargo test --locked --lib --features eframe/x11 actual_opaque_depth_order -- --ignored
node "$COCOS_DEPTH_DEMO_DIR/serve-depth.mjs"
```

The export directory must be new. Omit COCOS_DEPTH_DEMO_DIR for a test-only run.
Open the printed loopback URL. **Đảo thứ tự vẽ** flips submission order.
**Đổi gần / xa** swaps the two z coordinates. Only the latter changes the
visible surface in the overlap.

## Evidence

The Editor resolves both assets, exports the normal meshV2 packet and verifies
the original staged bytes. The Engine checks the initial PNG and a live
capture against that receipt. The developer page then uses the same resources
and changes SubModel priorities to force opposite orders. The opaque sort key
considers these priorities before camera distance. Reversing the hierarchy
alone would not demonstrate reversed draws.

| Closer owner | Actual draw sequence | Center RGB |
| --- | --- | --- |
| Blue | Blue → Jade | 54, 113, 182 |
| Blue | Jade → Blue | 54, 113, 182 |
| Jade | Jade → Blue | 54, 226, 182 |
| Jade | Blue → Jade | 54, 226, 182 |

Each case must submit two draws and 34 triangles. The page identifies each
successful primary command buffer draw by its InputAssembler and restores
the original method after sampling. Side probes at x = ±4.2 confirm both
outer facets remain visible. Allow one byte of RGB rounding per channel.

A separate in-memory copy changes LESS to ALWAYS and recomputes the Effect
digest. The first order must now show the farther Jade pixel while both
outer samples and counters stay unchanged. The original scene, receipt,
production stage and exported demo retain normal depth testing.

This covers orthographic opaque geometry under software WebGL2. Equal-depth
ties, transparent sorting, hardware GPUs and native backends are separate cases.
