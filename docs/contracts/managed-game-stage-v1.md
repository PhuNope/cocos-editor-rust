# Managed game stage producer — v1, initial profile

Engine CLI: node scripts/managed-game/stage.mjs <native-scene> <empty-assets-dir> <width> <height>.
Trusted stable input and private caller-owned existing empty assets directory.
Compiler is Engine-local @cocos/ccbuild, HTML5 ESM BUILD, fixed base/2d/ui/gfx-webgl/legacy-pipeline.
Profile managed-game-webgl-scene-v1 is deliberately component-free, rejects
script/component classes, external UUID dependencies, prefab links and invalid
table references; no physics, project scripts, arbitrary asset packaging or
configurable feature selection. Design integers 1..4096; scene max 1 MiB.
This is limited structural preflight, not full native graph validation.
Output uses portable lowercase paths and bounded compiler inventory. Exact
native scene bytes copied, config/profile, import map, canvas page, candidate
game.init/run/director.runSceneImmediate entry. No authenticated readiness,
renderer acceptance or successful boot claim; builtin resources and real
authored export/boot still to be qualified. No game receipt in Engine producer:
Rust owns sealing/reload and independently compared scene. On failure caller
discards private directory; no publication or arbitrary recursive deletion.
Mandatory CI actual compiler test is stage-only, fixture is not a qualified
runnable scene. No change to existing physics gates or production Play routing.
