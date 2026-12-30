# GD11E — managed nested UI panels and vertical ScrollView

Windows-first, complete phase source before testing. Extend the managed Sprite UI profile, not arbitrary native Canvas/ScrollView component deserialization.

- Author an empty, unrotated, unit-scale Node as an explicit Panel (width, height, content height, scroll offset, wheel step). Root or nested under an existing Panel, bounded depth 8 and count 32. Hierarchy is actual Cocos native Nodes; Sprite leaves bind exact UUIDs, retain local transforms and sorting. No path lookup or reassignment of authored IDs.
- Layout Lab can bake sibling Sprite children to the panel content rectangle (viewport top anchored, larger content extends downward). Root responsive groups remain independent. Preview/apply/undo/save, no automatic authored change during play.
- During Game View, wheel over the actual viewport moves direct runtime children in local Y between 0 and contentHeight-height; deepest visible panel gets first opportunity, bubbles to outer panel at boundary. Native input transport bounded, focus/click resets before scroll; no scroll when paused. Compound ancestor viewport clips intersect Sprite-local clip, including nine-slice and atlas patches. Offscreen controls cannot focus or click. Read-only Remote Inspector scroll offset and maximum, detached runtime state.
- Actual Windows gate: nested Panel children, actual native wheel and clip pixels/state, reverse scroll, unchanged authored disk bytes, clean Stop. Keep prior full gates.
- General arbitrary rotated/scaled UI containers, native TextInput/IME, dynamic localization/font fallback still unqualified. No platform expansion.
