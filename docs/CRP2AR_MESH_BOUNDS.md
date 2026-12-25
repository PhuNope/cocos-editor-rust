# CRP2ar · Indexed mesh bounds alignment

Native Layout adds Bounds X and Bounds Y. Select two or more eligible static
direct-root mesh leaves. Start/Center/End now also select min/center/max
bound for the Bounds buttons; the first selected owner's corresponding
world bound stays fixed. Compute bounds from actual indexed .mesh vertices,
using local XY scale and Z rotation, not UITransform or a nominal pivot box.
Explicitly reject X/Y rotation and invalid mesh/transform/reference rather
than silently guessing. Negative scale supported by projected vertices.
Only translation on the requested axis changes; other coordinates, assets,
rotation and scale remain. Preview draws before/after mesh XY bounds and
Frame Layout fits both, Apply one existing Batch; Save separate.

Reuse the existing Camera V2 mesh format validator moved into domain, so
native layout cannot accept geometry the runtime parser rejects. Resolve
unique runtime asset UUID via the project index and existing bounded
read_text port, cache each distinct mesh once (max 16). The plan captures
asset bytes and modified time; check index/mtime during preview, re-read
exact bytes before Apply (including same-timestamp changes). Missing,
corrupt, editor-only or oversized mesh rejects before any command.
No runtime renderer or packet schema changes.

Acceptance: transformed indexed vertex bounds, distinct scales/rotation,
exact first-selection edge anchor, same-timestamp source change rejection,
UI pointer preview/frame/apply/Undo, real saved bounds Align Y min edge
cold reopen pixel comparison and clean Stop. Keep prior tests. Windows only.
