# EV0 inventory and EV1 standalone typed event core

Baseline Editor: 4db0c6532f3b3cbca3ac2bcf408ae1a03334cf60. Engine: bff1e52c01617aa81b37ab68272318cb904bab48.
Original roadmap: SERIALIZED_EVENTS_V2_ROADMAP.md. The shipping Button path remains GD3d plus legacy Cocos migration baseline; no automatic behavior switch.

## Inventory / migration boundary (EV0)

Audit: Engine `git grep -n -E 'EventHandler\[\]|EventHandler\.emitEvents|ClickEvent|define.*EventHandler|class EventHandler' HEAD -- cocos`; broader literal grep for EventHandler/ClickEvent/emitEvents in tracked TS, C/C++ and JSON; Editor `git grep -l -E 'ClickEvent|EventHandler|serializedClickSignals|dispatchSerializedSignals' -- src cocos-shared data tools tests docs`. The inventory distinguishes authored serialized callbacks from unrelated event dispatch.

| Current authored Engine location | Serialized member(s) / invocation | Future explicit contract |
|---|---|---|
| cocos/scene-graph/component-event-handler.ts + schema | cc.ClickEvent, target Node, component/_componentId, handler name, customEventData; emitEvents | Stable exact target/method/signature and parameter IDs; registry-generated callable; typed sources. No property lookup. |
| cocos/scene-graph/component.ts, index.ts, index.jsb.ts | legacy aliases and JSB public surface | Keep until migration and native/export parity. |
| cocos/serialization/instantiate-jit.ts | special-case cc.ClickEvent | Native codec + clone remap; preserve baseline until EV8. |
| cocos/ui/button.ts | clickEvents: touch event or keyboard Button; separate serializedClickSignals GD3d adapter | Event declaration per real source payload; fixed GD3d behavior retained until exact one-dispatch acceptance. |
| cocos/ui/editbox/edit-box.ts | editingDidBegan, textChanged(text, EditBox), editingDidEnded, editingReturn | Typed declarations preserving source and ordering. |
| cocos/ui/page-view.ts | scrollEvents, pageEvents(PageView, enum) | Preserve inheritance/source; distinguish scroll vs page event. |
| cocos/ui/scroll-view.ts | scrollEvents(ScrollView, enum) | Maintain existing UI dispatch and propagation. |
| cocos/ui/slider.ts | slideEvents(Slider) | Typed exact source reference. |
| cocos/ui/toggle.ts, toggle-container.ts | checkEvents(Toggle) | Typed exact source reference. |
| cocos/ui/ui-coordinate-tracker.ts | syncEvents(transform position, data) | Requires vector/typed data payload support. |
| cocos/video/video-player.ts | videoPlayerEvent(player, enum) | Real target-platform lifecycle verification. |
| cocos/web-view/web-view.ts | webviewEvents(view, enum, optional error args) | Explicit schema/version; native JSB/Web parity. |

Literal scan additionally identifies physics world/system and HTML text-parser event handlers (not this authored component callback contract; do not delete); Node/EventTarget, physics event delivery, UI bubbling remain untouched. This source inventory is not a native binary or all third-party project audit. Unknown project listeners and user scripts require actual EV7 dry-run/backup and repair.

Editor: data/builtin/package.json and data/export/cocos38-mapping.json define component schema/native mapping; src/domain/signals.rs currently stores bounded GD3d fixed Button rows as Node-qualified typed values (reject duplicate matching component classes); src/application/signal_edit.rs and src/presentation/panels/signals.rs implement detached draft, explicit one-Undo apply; src/infrastructure/scene_export/values.rs converts the checked row to native cc.SerializedSignalBinding; tools/check-scene-format.mjs and tools/scene-documents-contract.test.mjs plus tests/serialized_signals.rs and tests/fixtures/managed-game/serialized-signals.prefab verify that path. Engine engine-features/SerializedSignals.ts and scripts/serialized-signals/contract.test.mjs cover fixed adapters. EV1 intentionally does not alter these routes or their legacy data.

## EV1 implementation / wire v1

The public TypeScript `SerializableEvent<[a: number,b: string]>` accepts zero to four tuple elements. Runtime subscriptions may use arbitrary typed payloads; persisted declaration/binding types initially admit **boolean, finite number and valid Unicode string <= 4 KiB UTF-8** only. This restriction is explicit rather than accepting unsupported reference/object/collection types. A runtime event without configured persistence has no runtime schema; TypeScript supplies compile-time typing.

`configure(document, resolver)` validates, copies and deep-freezes the entire document atomically. No constructor, callable resolver or method invocation occurs during validation. JSON DTO:
- declaration: version 1, opaque stable eventId, ordered max-four {id,type} parameters.
- bindings: ordered max-64 listeners, each unique opaque listenerId, enabled flag, exact target {kind: component|scriptable|static,id}, method {id,declaringTypeId,signatureId,parameters}, argument rows.
- Each method parameter appears exactly once. An argument is a typed scalar constant or the event parameter ID: same scalar type, no coercion, reorder/repeat/subset allowed. Static identity equals declaring type identity. Unknown fields, duplicate identities, version, malformed values and disabled malformed rows fail; JS accepts plain parsed data only and does not evaluate accessors. Host must bound JSON before parsing and reject duplicate JSON property names where applicable; Rust parse bounds input at 2 MiB and rejects duplicate known fields. JavaScript Proxy inputs are not untrusted parsed JSON and are outside the validator boundary.
- Canonical checked output orders argument rows by method parameters and preserves listener/event order. Rust representation `domain::signals::serializable_event::Document` and TS share the golden document.
- No class/method name access or evaluation. A separately trusted host resolver receives frozen target + full method DTO, returning an exact callable or undefined; EV2 must implement the generated registry, validate method signature independently, resolve scoped target identity, enforce enabled/liveness and version invalidation. EV1 never trusts arbitrary project code to register a callable automatically.

Dispatch: enabled flag and owner lifetime, persistent rows in stored order before runtime registrations in insertion order. Ordinary mutate/subscribe/unsubscribe/reconfigure during dispatch affects the next invocation (including nested ones); once consumed before its callback and never re-fired, owner disposal immediately stops remaining calls and prevents future registration; no automatic disposal hook before EV3. Max 256 runtime registrations, 32 nested dispatches, 16 diagnostics per top-level call, exceptions isolated including diagnostic exceptions. Runtime subscribers do not enter `persistentDocument`. No automatic retries, async scheduling, conversion, automatic caller registry, editor-time invocation, native serialization, Cocos attach, or production build activation. No measured allocation claim.

## Acceptance

`tools/serialized-events/runtime.test.cjs` compiles the exact TypeScript feature and positive/negative tuple fixtures with the existing pinned TypeScript; runs shared golden, invalid schema, snapshot/order, dynamic argument mapping, isolated exceptions, disabled/disposal, mutation, once/nested and bounded dispatch tests. Engine mirror under scripts/serialized-events uses the same fixture/tests and COCOS_EVENT_TSC pointing to its compiler. Check byte parity between shared/Engine runtime source and fixtures; Rust workspace test `domain::signals::serializable_event::tests`. Source does not prove actual Cocos native loading: EV2 registry, EV3 native lifecycle and codecs, EV4 editor/native events, EV5–EV9 delivery/migration/removal/measurements await independent gates.

No tags, releases or deletion.
