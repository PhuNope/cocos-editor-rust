# CRP2e · Mixed Sprite and opaque Camera

Open runtime-mixed-opaque.scene in the paired Editor sample project.
Use Camera Play with crystal.mesh, crystal.mtl and panel.png in assets.
The crystal has one depth-writing material. The upper stripe redraws before
opaque and the lower after opaque. Each override uses an independent
stencil bit-zero write from the same nearly transparent Sprite. The writer
has alpha 1/255 so the fragment survives transparent pixel discard.
Both blue base stripes draw after the mesh.

## Reproduce on Linux

Set COCOS_MANAGED_GAME_NODE, COCOS_MANAGED_GAME_ENGINE and COCOS_TEST_CHROME
to absolute paths. Run from the Editor checkout with the Engine dependencies
installed. Optionally set COCOS_MIXED_DEMO_DIR to a new output directory.
The checker only exports after all pixel checks pass.

```sh
cargo test --locked --lib --features eframe/x11 actual_mixed_camera_pixels -- --ignored
node "$COCOS_MIXED_DEMO_DIR/serve-mixed.mjs"
```

Open the printed loopback address. Each button reloads the compiled game
with its own scene in a separate origin. No project files are changed.

| Mode | Expected result |
| --- | --- |
| Original | Upper center blue, lower center blue-gray. Outer ends blue. |
| Reverse | Center colors exchange positions. |
| Unmasked | Override extends to both ends, center colors unchanged. |
| Base | Blue base only over the crystal and background. |

The test checks 12 world points in each initial and streamed PNG. Use
a tolerance of two RGB levels for rounding and the writer. It also checks
the normal render-pass boundaries, Sprite draw counts and instance counts.
The variant harness is restricted to this sample and stays outside Play.
