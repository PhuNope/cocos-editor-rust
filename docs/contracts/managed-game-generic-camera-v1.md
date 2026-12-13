# Managed game generic Camera qualification — v1 (test-only extension)

Explicit optional --generic-camera argument after the four existing live
qualification host arguments. Default fixture qualification is unchanged.
The exact detached asset snapshot must satisfy the original receipt and
scene digest binding before browser launch. Only the existing SingleCamera
profile is supported. Derive scene name, unique Camera owner path (child
indices, root to owner, depth <=64), owner name/local position, projection
and RGBA from validated native scene bytes; reject invalid ancestry,
inactive ancestors, duplicate backlinks and invalid design (1..4096).
No selection by name; duplicate names are allowed. Verify actual Engine
scene, active owner and local position (relative tolerance 1e-5), on-screen
Camera projection/clear color and existing WebGL, Director and render
operation gates. Design is validated from bound config, not proof of
physical framebuffer dimensions. Preserve exact readiness, post-ready
frames, stop deadline and cleanup. No broader scene/script/asset profile,
production host or Play routing; no full graph equivalence or pixel claim.
