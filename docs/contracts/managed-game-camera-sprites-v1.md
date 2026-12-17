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
