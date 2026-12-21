# Camera V2 Sprite layers v1

The option `--camera-sprites <packet>` selects
`managed-game-webgl-camera-sprites-v1` for two to 64 Sprite owners, or
one with Sorting2D. Existing plain Camera and single Sprite profiles
remain strict. Every Sprite follows the full-image v1 restrictions,
with an optional enabled cc.Sorting2D on the same root child. All three
component types must have unique bidirectional owner links. No other
components or external references are added.

| Sorting Layer | Stored ID | Draw rank |
| --- | ---: | ---: |
| Background | 1 | -1 |
| Default | 0 | 0 |
| Foreground | 2 | 1 |

Draw in ascending rank, signed 16-bit _sortingOrder, then sibling index
in scene._children. A missing Sorting2D means Default and order zero.
A later draw blends over earlier ones. Layer IDs are separate from camera
visibility masks. The initial ordering belongs to the play snapshot.

Use up to 16 distinct texture UUIDs. Concatenate the existing full-image
Sprite packets in ascending ASCII UUID order into sprite.rgba (at most
16 MiB including headers). Require the exact referenced set, with no
duplicate, missing, reordered or trailing data. Compare staged bytes to
the worker's packet. Each unique UUID gets one decoded texture and one
shared SpriteFrame per session. Batch adjacent draws with equal texture
only, up to 32 instances in one WebGL2 draw. Do not regroup across another
texture. Release shared resources once when the page closes.

## Render Objects v1

A single optional v2.RenderObjects on the Camera selects the stack
profile even with a single Sprite. Remove this editor descriptor from a
copy before native export. When enabled, put exactly the following
renderObjectsV1 object on table[0] in the verified play snapshot. Consume
it before native deserialization. Other profiles reject this field.

- filter and writer are uint32 layer masks, independent of Sorting2D.
- material is 0 original, 1 solid color or 2 grayscale. color is RGBA8.
- stencil is 0 off, 1 Equal or 2 NotEqual.

After the original transparent draws, redraw visible filter matches
in painter order. With stencil on, first clear reserved bit 0, then
write a 1 for visible writer fragments with positive effective alpha,
without color writes. Test only that bit on the redraw and clear it
afterwards. Preserve other bits and restore front and back state.
Require a stencil attachment for a masked redraw. Empty filters do
nothing. No writer means the bit stays zero. Solid replaces RGB and
multiplies effective alpha by color alpha. Grayscale uses tinted RGB.
Reuse texture uploads but never join batches across pass boundaries.

## Project Material · RO2a

Mode 3 additionally requires materialUuid (canonical Assets URL UUID)
and passIndex (0..15). Absent passIndex in the editor defaults to zero.
Disabled features and modes 0..2 emit neither field nor material files.
Only --camera-sprites accepts the optional --material <packet> suffix.
The worker resolves a runtime .mtl (64 KiB) and a unique .effect
(128 KiB) by .effect.meta importer and UUID, up to 256 indexed runtime
Effects. The exact UTF-8 JSON packet is at most 1 MiB and contains
uuid, passIndex, material, effectUuid, effect, materialSha256, effectSha256.
Both sources are strings hashed as UTF-8. Seal it as sprite-material.json
and verify bytes against the worker copy. Recompute sprite-pass.json
from this packet before admitting the Game View host.

The cc.Material subset uses _effectAsset, _techIdx and one _props entry
per pass containing mainColor as cc.Color RGBA8. Optional _defines
entries must be empty. CCEffect uses JSON-form metadata with techniques
and passes. Select a zero-based pass in the chosen technique (1..16
techniques and 1..16 passes per technique). Use sprite-vs:vert and a
local CCProgram named by <id>:frag. No external includes or defines.
Use vec4 frag(vec4 source, vec4 mainColor) and top-left uv. Source is
the tinted Sprite sample. RGB is straight alpha and output alpha
multiplies source coverage. Apply the selected program only to the
filtered redraw. Reject unsupported settings or failed compilation.
The base, stencil writer, sorting and texture bindings stay unchanged.

## RO2b · Sprite variants

Extend RO2a with optional pass-local detailTexture (cc.Texture2D UUID
from the Editor Assets URL) and up to 16 boolean or signed 16-bit integer
defines per pass named RO_[A-Z0-9_]+ (max 64 characters). Emit sorted
numeric macros, including 0 for false. Use them in GLSL expressions.
The selected detail PNG joins the same canonical sprite.rgba UUID set,
limits and upload cache. Bind on unit one with the Sprite sampler and
restore texture and sampler after drawing, even on error.

The material packet now carries chunks, an object mapping include ID
to exact UTF-8 source. Use standalone #include <id> lines under the
fixed assets/chunks root, e.g. <fx/blend> loads fx/blend.chunk.
IDs contain slash-separated ASCII alphanumeric, underscore or hyphen
segments, up to 128 characters total. Capture the Effect-wide graph
with at most 32 files, 8 nested levels, 32 KiB per file, 128 KiB total.
Expand selected pass dependencies once in first-use order, reject
cycles, missing or surplus chunks and other preprocessing directives.
The sealed receipt covers chunks and pixels. Host recomputes the pass.

## RO2c.2a · Effect sampler bindings
A JSON CCEffect pass can declare a properties map such as
`"properties": {"maskTexture": {"type": "sampler2D"}}`.
Declare all auxiliary samplers together. Without this map, existing
single-detail passes may still use detailTexture. Names start with a
lowercase ASCII letter, contain only ASCII letters and digits, end in
Texture, are at most 48 characters and exclude imageTexture. Limit four.
Each must occur in the expanded fragment and have a matching cc.Texture2D
in the selected Material pass. The stage rejects missing or surplus bindings.
The sealed pass uses samplers [{name, uuid}] in ASCII name order.
Variant identity includes the ordered names and expanded shader source.
Texture UUIDs affect packet identity only. Resolve each unique PNG once
within the existing 16-image and 16 MiB budgets. Unit zero belongs to
the Sprite. Units 1–4 are temporarily bound during redraw and restored
on failure as well as success. Update Engine and Editor together.

## RO2c.2b · Numeric uniforms
A JSON CCEffect pass can mix sampler declarations with up to 16 numeric
properties. Names match `^u[A-Z][a-zA-Z0-9]{0,46}$` and cannot end in
Texture. Each name must occur in the expanded fragment. The stage emits
the GLSL declarations. Do not repeat them in CCProgram.

| Effect properties entry | Corresponding Material _props entry |
| --- | --- |
| `"uGain": {"type":"float","range":[0,2]}` | `"uGain": 1.0` |
| `"uOffset": {"type":"vec2"}` | `"uOffset": [0,0]` |
| `"uTint": {"type":"vec3"}` | `"uTint": [1,1,1]` |
| `"uScale": {"type":"vec4"}` | `"uScale": [1,1,1,1]` |

Values must be finite when converted to float32. Only float allows an
optional inclusive range with strictly increasing endpoints. Values must
exist in each corresponding Material pass. Inspector resolves the Effect
through the importer UUID in .effect.meta when the Material has numeric
keys. Reload after external edits. Stage verifies the selected pass and
the host checks the derived uniforms [{name,type,value}] in ASCII order.
Variant identity includes ordered names and types. Values belong to the
pass packet and are uploaded on redraw with cached program locations.

## RO3a · ordered Sprite features (2026-12-18)

The Engine accepts an optional renderObjectsV2 array on table[0] in the
stack profile. Omit renderObjectsV1 when sending V2. Both fields are
snapshot metadata consumed before native deserialization. A legacy V1 snapshot is equivalent to one enabled afterTransparent entry.

```json
{
  "renderObjectsV2": [
    {
      "name": "Highlight",
      "enabled": true,
      "event": "afterTransparent",
      "settings": { "filter": 2, "writer": 4, "material": 1, "color": [255, 180, 0, 255], "stencil": 1 }
    }
  ]
}
```

Accept 0–16 entries. Require exactly these four fields and validate
settings as a V1 descriptor even when disabled. Names may repeat and
must be nonblank strings of at most 64 UTF-16 code units. Skip disabled
entries for resources and draws. Active project overrides use the RO3c packet below.

Managed Builtin WebGL2 schedules the following in order, preserving source
order within each event. IDs are serialization keys, not sort priorities.

1. beforeOpaque (2)
2. Builtin opaque/mask queue
3. afterOpaque (3)
4. beforeTransparent (1, Before World Sprites)
5. Sorted world Sprite base once
6. afterTransparent (0, After World Sprites)

Each matched group gets a dedicated blend queue. A stencil writer and
its redraw share one command. Opaque events select world Sprites by layer.
The base still runs and can cover earlier redraws. For the optional meshV1 binding see the
[Camera contract](managed-game-camera-profile-v1.md). Readback stays at EVENT_AFTER_RENDER.
Skybox, post and depth events are unavailable. Each matched feature
leases its program separately. Color blends with existing color. Depth
is off. Masked entries clear, write, test and release stencil bit zero
independently. Check stencil availability before any Sprite submission.


## RO3c · independent project overrides (2026-12-18)

Collect distinct (materialUuid, passIndex) pairs from enabled Material
Asset entries in first authored occurrence order, before event sorting
or layer filtering. Zero pairs require no material files. One pair uses
the existing object format. For 2–16 pairs sprite-material.json is an
array of the existing source records and sprite-pass.json is an array
of the corresponding derived passes in the same order. The combined
source packet stays within 1 MiB. Verify count, order, identities,
dependency digests and exact derived bytes before admitting the host.

The Editor reads each selected Material once per capture and packs the
union of Sprite and selected sampler UUIDs in sprite.rgba within the
existing 16 texture and 16 MiB limits. Bind draws by pair after event
ordering. Each feature retains independent uniforms, texture bindings
and a program lease, including when another feature uses the same shader.
