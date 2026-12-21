# Managed Camera V2 · WebGL2

The component-free profile rejects Camera and mesh data. Camera profiles
require one active Camera, a solid clear, finite valid clipping range and
u32 visibility. No arbitrary external UUIDs, scripts or project shaders
are accepted by the mesh binding. Existing Sprite contracts still apply.

## Optional meshV1 on SceneAsset

One enabled cc.MeshRenderer on a dedicated active DEFAULT root child.
The camera must see DEFAULT. Shadow casting is off. Rust resolves one
runtime .mesh (model, 512 KiB) and one .mtl (material, 4096 bytes) by
unique indexed UUID. The private snapshot replaces the renderer with
inline meshV1 containing child (zero-based root child ordinal), mesh
(uuid, positions, indices, colors) and material (uuid, tint). The source
files omit uuid. Positions are flat xyz floats within ±10000, 3 to 4096
vertices. Colors are RGB bytes per vertex. Indices are zero-based triples
for 1 to 8192 triangles. Tint is three RGB bytes. No extra fields.
Scene size stays capped at 1 MiB. Receipt covers the exact scene and
the trusted runtime module. Bind the mesh to the deserialized owner
before scene activation. Apply tint multiplicatively with opaque depth
testing and writes. No migration for scenes without the packet.

## Optional meshV2 on SceneAsset

For 2 to 64 eligible owners, replace meshV1 with meshV2. Both versions
are mutually exclusive. Keep the same owner, asset and total scene limits.
The meshes and materials arrays contain up to 16 distinct records each
using the V1 fields, sorted by UUID on export. The bindings array stores
child, mesh UUID and material UUID in strictly increasing child order.
Reject missing, unused, conflicting and duplicate assets.
Share geometry by mesh UUID and surface by material UUID within one scene.
The material supplies the RGB tint uniform. Release each resource on the
last owner's destruction. A single owner keeps the V1 packet.
