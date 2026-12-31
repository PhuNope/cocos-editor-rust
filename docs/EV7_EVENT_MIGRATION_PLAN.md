# EV7 — Offline legacy serialized event migration

Windows-first Editor. EV7 retains EV4–EV6 ABI and runtime fallback bridges until EV8. Migrates GD3d Button Signals and audited cc.ClickEvent/Component.EventHandler lists into actual SerializableEvent managed graph; no listener execution during review. The other audited call sites (VideoPlayer, WebView, UICoordinateTracker) expose videoEvent(string), webEvent(string), syncEvent(x,y,z,scale) with the same once-only guard. Existing object/enum payloads require explicit scalar repair, not implicit conversion. Coordinate tracker reports scale=1 when scale projection disabled. WebView error objects remain in Node notifications, not the persistent scalar ABI. Platform video playback, native WebView, mobile and PC are not qualified by headless callback tests.

## Workflow

Project Health → EV7: copy PowerShell dry-run command. Save all and close the Editor before Apply/Undo. Set trusted COCOS_SEMANTIC_NODE, COCOS_SEMANTIC_TOOL (snapshot.cjs), COCOS_SEMANTIC_TYPESCRIPT. Preview semantic snapshot doesn't persist IDs/settings; run normal semantic refresh first if stable interface IDs are missing.

    & .\cocos_editor_rs.exe --event-migration plan "D:\Project" > review.json
    & .\cocos_editor_rs.exe --event-migration plan "D:\Project" repairs.json > reviewed.json
    & .\cocos_editor_rs.exe --event-migration apply "D:\Project" <fingerprint> repairs.json
    & .\cocos_editor_rs.exe --event-migration undo "D:\Project" <transaction>

Report lists exact asset/owner/field/row and digest, candidate methods, blockers, before/after SHA-256 and review fingerprint. Apply regenerates checked semantic catalogue, requires identical fingerprint and zero blockers, rechecks saved assets and sources, backs up original and candidate bytes outside assets in .cocos-event-migration/<transaction>, then uses checked same-directory atomic publication. Failure reverses applied changes; crash recovery uses same Undo with exact before/after journal checks. Refuses later user edits; retains backup when conflicting. Lock serializes cooperating migration processes; project must be closed. If a process crashed holding .cocos-event-migration/.lock, first verify no migration process is running, remove only that stale lock, then Undo the prepared transaction. A new run after Undo receives a fresh journal and never overwrites an earlier backup. Not a distributed transaction against unrelated concurrent programs. Undo byte-exact and idempotent.

Plain scenes, prefabs and resolved variant overrides preserve exact IDs, topology, unrelated JSON and inherited changes; checked variant roundtrip. ScriptableObject supports explicitly selected static/self targets, not scene components. Raw native SceneAsset/Prefab object tables: migrate audited hosts, exact native table references, compact removed legacy rows and remap native __id__ references. Legacy data outside audited owners/mixed managed+legacy carriers are blocked. Custom raw native owner must first be imported into checked editor schema; unknown/nested unsupported data stays untouched. Native class IDs must already match compiled catalogue; no guessing compressed script UUID aliases.

## Repair JSON

    {
      "fields":[{"host":"Game.Owner","legacyField":"handlers","eventField":"changed"}],
      "rows":[{
         "asset":"assets/main.scene","owner":42,"field":"clickEvents","row":0,
         "legacySha256":"<exact hash from report>",
         "target":{"kind":"component","id":"component:17"},
         "methodId":"<stable method ID from report>",
         "arguments":[{"source":"constant","parameterId":"<exact id>","value":"original string"}]
      }],
      "reviewedSources":{"assets/Unrelated.ts":"<exact source hash for reviewed unrelated use>"}
    }

Owner = authored ComponentId (SO 0), native table index+1. Auto migration only unique public same-name zero-arg method/no custom data, exact textChanged first string, GD3d scalar action. Other rows require exact target/method and complete checked mapping (constant/event/converter); no first-match duplicate or coercion. Existing typed plus legacy data is conflict. Repairs digest-bound and IDs deterministic. Exact converted rows make rerun inert.

tools/semantic-index/legacy-event-audit.cjs <project> [repairs.json] uses TS AST/import aliases and suggests explicit mapped invoke calls. Edit custom declarations/calls in external IDE and regenerate checked semantic metadata before migration. Arbitrary user code isn't rewritten blindly. Review hashes only for unrelated false positives; EV8 must remove remaining actual legacy source dependencies before deleting bridge.

Acceptance: checked real catalogue; native Cocos raw legacy ClickEvent/custom data, duplicate exact target, GD3d and Unicode dynamic callback. Transaction tests deterministic dry run, stale sources, scene/prefab/variant/SO, unknown fields, row repair, rollback, Undo conflict/idempotence. EV6/EV5 and EV1–EV4 browser regressions retained. Windows G0/ZIP and paired Engine gate.

CI note: EV5 and EV6 independent smoke gates now require exactly 12 and 17 checks; EV7 combined baseline requires exactly 123. Previous generic 20-check minimum rejected a successful EV5 result before EV6 could run.
