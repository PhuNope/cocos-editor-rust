# GD3c · Group/Ungroup, reusable scene & prefab browser, inheritance safety

Windows Editor only. Full phase code before testing.
- Group selected unlocked sibling roots under a uniquely named identity
  Group at the first selected sibling's boundary. Keep node/component refs,
  local/world transform, hierarchy order; one Undo. Ungroup one plain
  identity, active, untagged, component-free wrapper, reject referenced
  wrapper, prefab links, protected children, non-identity transforms or
  inherited structural edits. Reparent children at wrapper slot then remove
  wrapper in one undo step. No runtime groups API/schema addition.
- Reusable Content panel: fresh bounded Scene/Prefab list, searchable by
  name/path/type; exact UUID+URL identity, explicit Open (scene document),
  Edit (isolated prefab stage), Instantiate Prefab, Insert Scene Copy
  (detached identity wrapper with remapped typed refs, no live scene link
  or runtime additive loading), Create Variant. Inspect dependency edges
  and errors for chosen content, base vs nested links. No double-click
  instantiation. No writes on search/inspect.
- Dependency graph visits canonical prefab UUIDs, verifies base UUID/URL
  fallback and nested links including variant-added subtrees; bounded depth,
  files and edge count; diagnostic cycle path, missing/ambiguous/malformed
  sources. Preflight open/instantiate/create variant, prospective draft/save
  and instance Apply/revert override writes; reject candidate reaching
  current prefab stage or any enclosing instance instead of fallback placement.
  Scene Copy checks nested dependencies, rejects copying an active/source owner.
- Prefab typed node refs are translated scene IDs -> prefab file IDs when
  creating assets, and file IDs -> fresh instance IDs during instantiate.
  External scene refs become null in reusable file only (original instance
  retained). Variant additions allocate stable IDs when no collision, otherwise
  remap globally across additions and override properties; preserve complete
  nested prefab links, avoid base component/node identity collisions.
  Do not invent cross-scene references. Instance reference property comparison
  compares mapped owner IDs; whole-instance revert keeps unique matching
  linked identities, rejects removal of externally referenced old nodes.
- In isolated variant stage, show inherited/local nodes and current draft
  flattened override rows (same immediate base). Revert one selected draft
  override via explicit Undo command, no file/base write until Save.
  Reject stale source/base, incompatible structural edits and referenced
  removed nodes; preserve monotonic ID allocator. Variant remains diff,
  no flatten. Existing prefab variants and instance apply routes retained.
- Tests: Group/Ungroup parent ordering/refs/locks, cycle/missing/source
  rejection incl variant and nested links, typed refs round trip, variant
  added nested link + ID collision remap, inherited draft revert/undo/source
  unchanged then Save, actual browser panel selection/actions/scene copy.
  Retain exact Windows ZIP/G0/paired Game View; no runtime packet changes,
  push both main fast-forward, no tag/release. Next GD3d typed Signals UI.

Windows qualification correction: the existing sample Enemy prefab had
UITransform id 27 equal to its root node id. Assign component id 30,
leaving root and every node reference unchanged. The strict dependency
graph validator remains intact; explicitly cover Enemy alongside Coin and
the Big Slime variant in the Scene View drop regression.
