# Managed Game Camera Sprite v1

The explicit stage CLI option `--camera-sprite <packet>` selects
`managed-game-webgl-camera-sprite-v1`. The Editor's Camera V2 action
uses this variant for a snapshot containing a Sprite. The component-free
and Camera-only profiles retain their original restrictions.

Admit one enabled camera as in Camera v1 plus one active direct child
of the scene with only enabled cc.UITransform and cc.Sprite components.
Require a positive custom content size up to 4096 per axis, unit-range
anchor, SIMPLE type, CUSTOM size mode, RGBA tint, no grayscale and a
layer visible to the camera. No Canvas, atlas, material override, user
script, prefab, nested sprite or additional asset reference. The single
_spriteFrame reference must be typed cc.SpriteFrame.

Resolve one indexed runtime PNG by exact editor UUID. No guessed paths.
Decode on the Rust worker with a 4 MiB input limit and dimensions 1..1024.
Only a full-image frame is supported. Its runtime UUID equals the texture
asset UUID within this profile. The private sprite.rgba file contains

- 36 lowercase ASCII UUID bytes in canonical hyphenated form
- two big-endian u32 values for width then height
- exactly width times height times four bytes of straight RGBA8, top row first

Validate the dependency before compilation. Include sprite.rgba and the
trusted camera-sprite.mjs in the sealed inventory. Rust compares the
staged packet byte for byte with its own packet. The page binds exactly
one deserialized Sprite reference to a Texture2D-backed SpriteFrame.
Use a dedicated WebGL2 unlit pass after Camera rendering with the live
view-projection and node world matrices, anchor, size, tint and alpha.
No implicit Canvas batching or fallback drawing. Validate pixels during
a paired EditorApp session and require normal Stop and cleanup.
