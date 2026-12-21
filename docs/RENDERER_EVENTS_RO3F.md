# CRP2c · Render Objects in managed Camera V2

![Forward ordering](diagrams/renderer-event-order.svg)

Both inline Camera stacks and Renderer Assets use the same schedule.
Before Opaque (2) and After Opaque (3) redraw layer-filtered Sprites
around the Builtin opaque/mask queue. Before World Sprites (1) and
After World Sprites (0) surround the sorted Sprite base. Old keys remain
stable. A solid base Sprite can hide earlier overrides. Try translucent
Sprites to see the difference.

Disabled and empty filters are omitted from the preview. Play also skips
unmatched layers. Skybox and Post Process remain reserved. The diagnostic
page adds meshes at runtime. Ordinary managed scenes still require the
existing Sprite profile. See the [contract](contracts/managed-game-camera-sprites-v1.md).
