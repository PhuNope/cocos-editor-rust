# Camera V2 · MeshRenderer

Open sample-project/assets/scenes/runtime-mesh.scene and use managed Camera
Play with the matching Engine. The blue crystal is authored on the Crystal
node, a root child on DEFAULT. Edit crystal.mtl and restart Play to change
the tint. White [255,255,255] preserves vertex colors.

For [shared resources](SHARED_MESH.md), add one cc.MeshRenderer per dedicated
active DEFAULT root child. Assign a .mesh model and one .mtl in Materials. Keep shadows
off and include DEFAULT in Camera visibility. The .mesh JSON holds flat
positions, vertex colors and triangle indices. The .mtl contains tint.
See the [binding and limits](contracts/managed-game-camera-profile-v1.md).
FBX, glTF, skinned models and custom mesh shaders are outside this slice.

The paired Rust test actual_managed_mesh_host needs COCOS_MANAGED_GAME_NODE,
COCOS_MANAGED_GAME_ENGINE and COCOS_TEST_CHROME. Run it with cargo test
--locked --lib --features eframe/x11 actual_managed_mesh_host -- --ignored
on Linux.
