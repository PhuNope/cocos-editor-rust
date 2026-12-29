# GD3d · Signals-style Button Click authoring

Goal: one complete vertical slice from native Editor authoring to actual Engine
Button dispatch. Keep the existing EV0–EV9 replacement roadmap separate: no
reflection, arbitrary script calls, implicit coercion, static targets, dynamic
tuple arguments, or deletion of legacy authored events before their migration.
Button Click has no serializable event argument in this slice.

1. Domain: typed bounded versioned listener values nested as ordinary Value
   objects, stable random IDs per listener, order/enabled/target/action/constant.
   Use a scoped Node ref plus an explicitly supported component class and reject
   duplicate matching components (never pick the first). Reuse typed reference
   remap, prefab override, history and same-stage identity. Preserve broken
   disabled bindings; reject enabled missing/ambiguous/malformed references.
2. Editor: Node > Signals, Inspector entry, source selected Button (single
   exact instance), target list with authoring node and component IDs, method
   registry and matching bool/text/number input. Add/Edit/Remove, enable and
   reorder, search, explicit Apply/Cancel draft. Epoch, previous list and
   source ID checked before one undoable SetProperty; no edit-time invocation.
3. Native exporter maps the list to cc.SerializedSignalBinding instances with
   direct native component references, not string/property lookup. Engine
   Button uses typed explicit callable adapters for Label.SetText,
   Label.SetFontSize, Sprite.SetGrayscale, Sprite.SetEnabled and
   Button.SetInteractable, including XR unclick; old clickEvents and Node
   CLICK remain untouched for migration, new authored bindings are not
   exported as old clickEvents. Skip disabled/invalid runtime bindings.
4. Verification after whole phase: Rust domain/history/native export and egui
   route; actual Chromium native prefab decode/instantiate and Button handler
   dispatch via Rust-authored fixtures, assert disabled and wrong type do
   not execute, two clones isolated, ordered last write, no pre-click change.
   Run Windows ZIP/G0 and paired Engine regression; no physical GUI claim.
   Push both main fast-forward only, no tag/release; next GD4 editor workflow.

G0 correction: declare serializedClickSignals as a hidden object array with
empty default in cc.Button schema (the dedicated Signals panel owns editing).
Retain exact mapping/schema equality. Separate source-audited custom native
fixture and negative controls cover typed argument and component-class errors;
upstream Cocos fixtures remain unchanged.
