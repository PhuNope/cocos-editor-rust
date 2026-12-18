# RO3f · Explicit injection capability and ordered preview
Camera V2 stages the legacy host pipeline with a managed Sprite hook in
`Director.EVENT_AFTER_RENDER` (see Cocos `cocos/root.ts`): the existing two
events surround the hook's Sprite base draw, not global 3D queues.
Cocos Builtin CRP has real opaque/blend queues in
`editor/assets/default_renderpipeline/builtin-pipeline.ts`, but its scripts,
resources and cameras are not part of this managed profile.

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
