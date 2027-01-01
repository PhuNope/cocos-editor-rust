# Full FC1: captured semantic graph and selected-root dependency closure

Open **Project Health → FC1 · Project Feature Discovery** and Scan saved project; use the same trusted host environment as [FC1b](FC1B_PROJECT_FEATURE_DISCOVERY_GUIDE.md). CLI remains cocos_editor_rs.exe --feature-discovery <project> [catalog-target]. The v2 report preserves FC1b conservative feature union and adds a semantic graph and selected-root candidate. No project modification, dependency installation, runtime execution, release or physical stripping is performed.

Optional saved configuration settings/feature-discovery.json:

```json
{
  "version": 1,
  "entries": ["assets/scripts/Bootstrap.ts"],
  "additive": ["assets/scenes/Extra.scene"],
  "preserveAssets": ["assets/prefabs/RemoteSpawn.prefab"],
  "declarations": ["types/cc.d.ts"],
  "packages": []
}
```

Paths are project-relative and must resolve to captured plain files/directories; no traversal, symlink or remote fetch. When no startup scene is configured, all saved scenes are roots; when no script entries are configured, all captured game scripts become conservative roots. Saved F5 startup, export presets, declared bundle folders, local future-content manifests, explicit preserve/assets and registered classes add roots. Installed declared production packages and explicitly selected packages are read as data, including declared transitive package directories; missing packages or native artifacts remain diagnostics. The tool does not run package scripts or npm installs. Common root .d.ts and types directory are captured; explicit declaration roots may include other saved .d.ts paths. Use actual matching Engine declarations from your established build workflow; missing/unmatched declarations are reported and no invented cc declarations are used. TypeScript host default libs are separately hashed. The fixed discovery compiler uses Web/browser package conditions, checks locally captured module edges and actual TypeChecker symbols (including aliases, reexports and registered class/interface targets). Project path aliases are supported with a bounded mapping; inherited tsconfig profiles are not claimed identical to build. Native platform conditions must qualify later.

The report shows the union of conservative required features and the **candidate** reachable graph with provenance (root, previous edge, kind), package runtime/type resolution, class/interface IDs and generic reference witnesses, selected vs not-reached inventory and candidate plan. Known local shader includes, glTF URI and bitmap font pages become resource edges; dynamic lookups, unresolved sources, remote URI and unsupported forms remain visible. Explicit review is separate from machine-resolved findings; preserve policy stays hash-bound as in FC1b. No feature is safe to remove merely because it is not reached. complete:false and buildQualified:false are invariant; captured-closure-checked if there are no open findings/conflicts describes only captured evidence, not game runtime or compiler clipping. Other targets and real engine exports, native assets, unsupported shader/font variants and remote trust still depend on FC0b/FC2/FC3+ and later platform gates.

Use Copy JSON or CLI for exact semantic/source hashes and graph details. Editor UI does not edit source, asset UUIDs, settings or reviews. Re-run after Save All. Previous v1 reports remain parseable as FC1b advisory.
