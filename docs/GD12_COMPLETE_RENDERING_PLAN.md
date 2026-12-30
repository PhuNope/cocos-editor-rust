# GD12 remaining scope (b–d), one implementation and qualification pass
Windows first. GD12a private actual material preview persists. This is the
qualified managed WebGL2 profile, not general Godot/native parity.

- **b** Visual Shader Graph: versioned typed scalar/color nodes, editable graph
  cards and connections, stable IDs, reusable local named subgraphs that can
  be imported from graph assets; deterministic Cocos managed Sprite Effect
  generation, type/arity/cycle/limit diagnostics; generated source preview;
  exclusive versioned Effect/meta/Material export, never overwrite last good
  assets; actual GD12a preview of generated Material. No arbitrary GLSL from
  graph, PBR, shader compute or WebGPU claims.
- **c** CPU billboard particle recipe on explicit root SIMPLE Sprite carrier,
  bounded seed, capacity, rate/burst, lifetime, point/disk, direction/spread,
  speed, gravity, size/alpha/color linear lifetime curves, loop or one burst,
  native Director update, F6 Play / Pause / Step / Stop, renderer filter and
  stencil preserved, no extra native scene objects or physics, reusable
  .particle recipe. Lighting/environment: scoped to unlit managed Sprite;
  Camera/clear background via existing authoring and inspector, actual
  unsupported feature diagnostics; no PBR/Light2D, compute, collisions,
  arbitrary mesh or native ParticleSystem parity.
- **d** Frame Debugger captures actual managed WebGL2 stage commands and
  submitted batches/instance counts, ordered event/feature/pass, layer filter,
  override Material/pass, stencil bit, color/depth state and exact program cache
  hits/misses/link durations; frozen selected frame/report navigation, copy;
  distinguish scheduled commands with no visible instance from real draws and
  unavailable GPU times; no synthetic native command/GPU metrics. Existing
  Profiler remains authoritative for native device counters.
- Test whole source in one pass: graph deterministic/reject invalid/no overwrite,
  emitter seed/curves/budget/step, frame report validation, actual Windows
  generated Effect and moving particle pixel + native Pause/Step/Stop, preserve
  source graph. New profile test and existing GD11F/GD12a gates.
