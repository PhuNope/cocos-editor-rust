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
