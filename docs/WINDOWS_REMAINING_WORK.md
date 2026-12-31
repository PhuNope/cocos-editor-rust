# Windows-first outstanding work register — 2026-12-31

The GD roadmap's numbered authoring phases do not replace the independent
Engine, serialization, toolchain and production roadmaps. GD19 is the new
readiness/evidence follow-on requested after GD18, not a claim of product parity.
Editor host remains Windows x64 MSVC; the game/Engine support matrix is separate.
No embedded Script Editor; use external IDE. A source/DTO or advisory
planner test is not native runtime qualification.

| Track | This integration / current boundary | Next dependency-gated milestone |
|---|---|---|
| GD18 specialist authoring | Reopenable GridMap/Terrain/Ribbon recipes, native static mesh bake/placement, exact weld, offline terrain triangle route and ray/vertex-light probe, planar pose IK. | Native Windows actual generated geometry/picking; Recast/agent, UV lightmaps/GI, occlusion culling, skin/IK and glTF conversion need dedicated live Engine contracts. |
| GD19 readiness | Exact artifact/source/setting inventory evidence, read-only project health, copy JSON. | Actual paired acceptance and hardware, deployment/signing policy, signed Engine provenance. |
| Serialized Events EV0–1 | [EV1](EV1_SERIALIZABLE_EVENT_CORE.md) standalone typed core/strict DTO, shared TS/Rust fixtures; existing Button behavior untouched. | EV2 compiler-generated callable registry with stable IDs; EV3 native graph/storage; EV4 Inspector; EV5–9 build roots, migration and measured parity. |
| Serialization S2/S3 | [Managed document model](S2_S3_MANAGED_DOCUMENT_EDITOR_MODEL.md), strict Rust graph/Record/Map validation and detached transactions with actual TS codec golden. | S4 [Managed Inspector](S4_MANAGED_INSPECTOR_PLAN.md) source implemented; Windows qualification pending. S5 [managed prefab/variant](S5_MANAGED_PREFAB_PLAN.md) native authoring gate passed; workspace example compile corrected in S6, repeat ZIP pending. S6 [native managed carrier](S6_NATIVE_MANAGED_PLAN.md) and S7 [security/performance/migration](S7_SERIALIZATION_HARDENING_PLAN.md) source implemented; exact Windows qualification pending. |
| Feature clipping FC1a | Engine managed-scene root discovery, exact-byte witnesses, advisory closure. | Complete script/asset/reflection/DLC inventory and real compile stripping/capability receipts; no partial graph used as whole-project proof. |
| GD13/14 | Native input rebind and persistent roots passed GD17 Windows. GD14 native audio still failed after first oracle fix, inspect exact job logs when ready. | Diagnose actual remaining audio failure; do not lower assertions or retry indefinitely. |
| Web runtime WR1a | Engine explicit JS/WASM candidate, feature closure, pinned Box2D package verification, sealed GD15 export receipt inventory; all reports buildQualified:false. | Rust DTO/UI and actual WR2/WR3 separately assembled runtimes, ABI and parity; no silent fallback. |
| TS7.1a | [Pinned legacy toolchain receipt](TS71_LEGACY_HOST_RECEIPT_PLAN.md), npm lock and exact observed TS 5.8.3/Node/esbuild bytes verified before acceptance. | Engine compiler inventory, TS7 native shadow diagnostics/emitter/API parity, actual Windows qualification; external IDE only. |
| Module build M/E | Existing pinned TypeScript/managed WebGL2 saved export; full application module/runtime integration remains gated. | Real generated arbitrary scene-script execution, ABI and target qualification; no host Node in player. |
| Rendering R/RO/SP, Canvas/VFX | Existing managed Render Objects, Camera V2, native unlit mesh/Sprite, uniform Material/Graph/CPU particle authoring. | Expand exact render contracts (Mesh/SkinnedMesh passes, multi-camera, complete stencil, actual runtime Light2D/Canvas/PBR and VFX), compile/prewarm evidence and target qualification. |
| Physics/Navigation/Content CP/IN | Existing managed Box2D V3 2D, input actions, local saved export receipts. | Native 3D solver, asset/native/script lifecycle; signed compatible content installation and actual target tests, no synthetic fallback. |

Each subsequent implementation is selected against its real dependencies. Do not
activate optional executable extensions, downloaded code or an alternative runtime
merely because a manifest/planner exists. Do not claim the whole project is
finished until the relevant active Windows acceptance gates are verified.
