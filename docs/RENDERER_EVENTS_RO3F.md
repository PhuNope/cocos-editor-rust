# RO3f · Explicit injection capability and ordered preview
As of CRP2b (2026-12-21) Camera V2 uses Builtin WebGL2. The two events
surround the world Sprite base inside a forward pass. The Engine places
these queues after opaque/mask. The Inspector shows Sprite-local order.
Only readback still needs the after-render event in this flow.

1. Keep serialized IDs 0/1 and keys afterTransparent/beforeTransparent.
   Label them After/Before World Sprites in Inspector. Type the reserved
   opaque/skybox/post boundaries, with actionable rejection instead of aliasing.
2. In Camera inline stacks and Renderer Assets, preview configured schedule:
   enabled nonempty Before World Sprites entries in source order, base draw,
   then enabled nonempty After World Sprites entries. Show invalid configuration
   instead of silently presenting a valid plan. The runtime can additionally
   skip unmatched Sprites for a specific scene.
3. Enforce capability in both staging and runtime scheduling. Compare exact
   Editor IDs and keys with the Engine catalog in the paired fixture.
4. Adding actual global queues requires the separate CRP packaging and real
   pixel gate. Do not enable those entries under Managed Camera V2.
