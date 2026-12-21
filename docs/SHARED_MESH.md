# Shared mesh verification · CRP2f

Use sample-project/assets/scenes/runtime-shared-mesh.scene. All three nodes
reference crystal.mesh. Left and Right use crystal.mtl and Center uses
jade.mtl. All are dedicated active root children on DEFAULT with shadows
off. One draw per renderer is expected. Sharing reduces duplicate geometry
and Material allocations without merging draw calls.

Run from the Editor checkout on Linux with absolute COCOS_MANAGED_GAME_NODE,
COCOS_MANAGED_GAME_ENGINE and COCOS_TEST_CHROME paths. Set COCOS_SHARED_DEMO_DIR
to a fresh directory if a standalone preview is wanted.

```sh
cargo test --locked --lib --features eframe/x11 actual_shared_mesh_lifetime -- --ignored
node "$COCOS_SHARED_DEMO_DIR/serve-shared.mjs"
```

The first phase checks the original Rust receipt, the initial Camera PNG
and a streamed frame. The separate browser harness checks object identity,
resource validity, framebuffer pixels and actual queue counts after deferred
destruction. The preview allows arbitrary removal order and reload.

| Remaining nodes | Mesh | Material | Draws |
| --- | ---: | ---: | ---: |
| Left, Center, Right | 1 | 2 | 3 |
| Center, Right | 1 | 2 | 2 |
| Right | 1 | 1 | 1 |
| None | 0 | 0 | 0 |

The normal scene does not include the preview controls. Limits are 64
owners, 16 mesh assets, 16 materials and the existing 1 MiB scene budget.
