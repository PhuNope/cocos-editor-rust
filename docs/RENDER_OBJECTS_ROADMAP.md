# Render Objects and renderer features · V2

Editor 10.4 / 13.16 and Engine R12, R13, R19. Scope is a reusable
renderer feature workflow for V2. The reference is
[Unity 6 URP Render Objects](https://docs.unity3d.com/6000.0/Documentation/Manual/urp/renderer-features/renderer-feature-render-objects.html).
Use Cocos assets, component types and pass tags. Keep the same renderer
profile and diagnostics in Play, Preview and Build as those targets land.

| Step | User workflow | Acceptance |
| --- | --- | --- |
| RO1 · PH2e.4f.3 | Camera feature in Play Camera V2. Select world Sprites by Layer Mask and redraw after transparents using Original, Solid Color or Grayscale. Optional writer layers and inside/outside stencil. | One WebGL2 Camera. Verify the half-diamond sample, untouched pixels, draw counts, alpha, sorting and GL state on failure. |
| RO2a · PH2e.4f.4 | Project .mtl, Effect UUID and Pass Index with the Camera V2 Sprite vertex stage and custom GLSL fragment programs. | Verify typed pass color, source hashes, two-pass selection and masked output. |
| RO2b · PH2e.4f.5 | Assign a project Material and pass index. Resolve effect, chunks, properties, texture dependencies and shader variants through R12 and SP. Distinguish material replacement from shader replacement preserving compatible properties. | Reject missing or incompatible inputs before play. Track hashes, reuse compiled variants and show which material breaks batching. Preserve source assets after stop. |
| RO3 | Ordered Renderer Features on renderer assets with camera selection, enabled state, names, duplicate, reorder and undo. Select injection points before/after opaque, skybox, transparent and post passes. | Stable event and list order. Declare color, depth, stencil reads/writes and reject invalid dependencies or target formats. |
| RO4 | Filter Objects by opaque/transparent queue, range, layers and shader pass tags. Support Mesh, SkinnedMesh and Sprite. Expose independent base-pass inclusion. | Only camera-visible matches draw. Show exclusions and pass order in Frame Debugger. Test occluded silhouettes and transparent ordering. |
| RO5 | Depth compare/write and full stencil reference, read/write masks, compare, pass/fail/depth-fail operations. Reserve bits per target with Canvas masks. | Two cameras, nested masks, portal, inverse mask, clear/load/store, MSAA and resize tests. Prevent state leaks even when a pass aborts. |
| RO6 | Ship typed feature registration and capability reports for WebGL2, WebGPU and native backends. | Compare actual captures and draw traces in Editor and player. Diagnose missing support per target. No silent fallback. |

RO1 passed Engine 50004557672. RO2a is scoped to one camera feature
with a fixed vertex interface and JSON-form CCEffect metadata. Material
source and pass settings apply at the next Play. Arbitrary Cocos material
states, multiple additional samplers and cross-session
caching remain planned. See the [paired contract](contracts/managed-game-camera-sprites-v1.md).

## PH2e.4f.5 · RO2b (2026-12-17)
Camera V2 now captures nested shader chunks, per-pass RO_ numeric
variants and one detail sampler. Use the Prism scene and paired
pixel checks. RO2c remains for general property reflection, additional
samplers and variant cache reuse before RO3 renderer feature ordering.

## PH2e.4f.6 · RO2c.1 (2026-12-17)
The Material Inspector derives controls from existing cc.Material pass
values. Edit mainColor, detailTexture and RO_ boolean or signed int16
defines. Test selection, field isolation, undo, redo and external conflicts.
RO2c.2 still needs general Effect metadata reflection, more samplers
and variant cache reuse. Engine 4a522d4 remains compatible.

## PH2e.4f.7 · RO2c.2a (2026-12-17)
Prism now combines detailTexture with the panel PNG as maskTexture.
Inspector derives up to four texture fields per pass from the Material.
Stage checks the selected Effect properties, and redraw binds in name
order. See docs/contracts/managed-game-camera-sprites-v1.md in both repos.
Check actual_editor_camera_prism and sprite-material.test.mjs after changes.
Next extend reflection to non-texture uniforms and reuse compiled programs.

## PH2e.4f.8 · RO2c.2b (2026-12-18)
Camera V2 Prism now exercises float, bounded float and vec2/3/4 uniforms.
See the numeric section in the paired managed-game-camera-sprites-v1 contract.
Test Pass 1 with uGain at 0.5 and restart Play. The filtered half darkens,
the other half stays unchanged. Check actual_editor_camera_prism with
default values. The stage keeps values out of the shader key. Linked
program reuse across draws with different materials remains RO2c.3.

### RO3a / RO3b · 2026-12-18

Engine 12bfad0 schedules two Sprite-local events. Editor now authors
ordered Camera components and exports their enabled subset with history
support. See runtime-render-features.scene. RO3 remains open for reusable
Renderer Assets, independent project Material/pass packets, additional
pipeline events and resource validation. Qualify actual_editor_camera_render_features
in a paired runtime before claiming end-to-end Play coverage.

### RO3c · 2026-12-18

Independent project overrides landed with Engine ea5d4b5 and
runtime-material-stack.scene. Verify live mixed-material Play next.
RO3 still needs reusable Renderer Assets, camera selection, resource
validation and other injection points.

#### RO3c · Game View qualification

The `actual_editor_camera_material_stack` EditorApp case opens the mixed
sample through Play Camera V2, checks Aurora Pass 0 on the stencil exterior
and oriented Prism Pass 1 on the interior from Game View pixels, then stops
and compares the authored scene and copied material dependencies byte for
byte. Run it on the paired Engine's delegated Linux and Windows Job hosts.
Compilation and packet-stage tests alone are not live acceptance.

#### Ordered Features · Pilot pixel regression

Coral in the ordered sample falls in the same color range as the Pilot's
orange. The EditorApp input test uses the last Pilot-off Game View frame
as an immutable background and detects only changed orange pixels. Keep
the authored Coral checks, toggle/movement checks and texture upload
checks. Actual paired Windows/Linux reruns are required.


Engine CI 50233608378 passed Mixed Material Stack on Windows and Linux.
Ordered Renderer Features passed the initial pixels and Pilot toggles but
timed out on the first click. The color-range check accepted changed
Coral-edge pixels as Pilot in a controlled WebGL/PNG replay. The test now
tracks the existing opaque teal cockpit in the pixels changed relative to
the baseline. This does not change engine rendering, input routing or
assertion tolerances. The replay is not paired EditorApp qualification.

### RO3d · reusable Renderer Assets
`runtime-renderer-asset.scene` points to `mixed-material.renderer`. The Camera
selects a project Renderer Asset while preserving its original inline stack;
clearing the reference returns to inline. The managed Play worker exports the
existing V2 packet and does not modify the sources. See
[setup and qualification](RENDERER_ASSET_RO3D.md). Actual paired Play/Stop for
this new source path is still required; pipeline events, resource validation,
multi-camera and other targets are not part of this slice.

### RO3e · Sprite attachment validation
The Engine derives each scheduled pass's accesses, rejects malformed or separated
mask writer/redraw pairs, and validates the default WebGL2 color target and
stencil before drawing. The Camera and Renderer Asset inspectors show each
authored feature's potential attachment use; zero layer mask/disabled skip.
No depth, additional execution events or new Render Objects packet fields.
Actual paired EditorApp Play remains a CI gate.

### RO3f · Injection capability and configured order
The Inspector distinguishes the two implemented Sprite-local boundaries from
global pipeline stages and previews the configured order. Editor and Engine
share stable IDs/keys and fail with a CRP capability diagnostic before staging
unavailable phases. No fallback and no new global injection point is enabled.
The next piece is packaging and qualifying a real CRP camera path before
adding opaque, skybox or post injection. See [RO3f](RENDERER_EVENTS_RO3F.md).
