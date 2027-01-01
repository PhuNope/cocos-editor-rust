# FC1b — Project Feature Discovery

## Windows Editor
Use a matching Engine checkout and the existing trusted semantic host Node 22.16 / TypeScript 5.8.3 (the standalone tool accepts any Node supporting its APIs, but exact compiler version is mandatory). Example PowerShell before launching Editor (replace directories; do not set these from game project data):

```powershell
$env:COCOS_SEMANTIC_NODE = (Get-Command node).Source
$env:COCOS_SEMANTIC_TYPESCRIPT = 'D:\Cocos\cocos-editor-rust\tools\semantic-index\node_modules\typescript'
$env:COCOS_FEATURE_PLAN_TOOL = 'D:\Cocos\cc-engine-custom\scripts\feature-clipping\plan-project-cli.mjs'
& 'D:\Cocos\cocos_editor_rs.exe' --project 'D:\MyGame' --engine 'D:\Cocos\cc-engine-custom'
```

Install the pinned semantic host dependencies in its trusted checkout using `npm ci --ignore-scripts --no-audit --no-fund` before configuring. In **Project Health → FC1b · Project Feature Discovery**, Save All, choose the catalog target, then **Scan saved project**. The explicit read-only host request is asynchronous. Review required vs preserve roots, dependency closure, conflict and unresolved findings, filter by feature or asset path, Locate matching assets, Copy the complete JSON (first 200 matching rows are shown). No changes to scene, settings, import identities, build or release. Re-scan after edits. Catalog targets are design options, not platform qualification.

CLI: `cocos_editor_rs.exe --feature-discovery D:\MyGame web-webgl2`. The same checked adapter invokes Engine's `plan-project-cli.mjs <project-directory> <trusted absolute TypeScript module> [target]`. Its compact JSON has source byte hashes, module edges and asset UUID references, precise feature witnesses, excluded directories, unresolved findings and advisory planner result or conflict. Fingerprint detects accidental modification, not authentication. The CLI rereads exact files and inventory before returning; limits 4,096 entries, 32 MiB/file, 256 MiB aggregate, 12,000 evidence rows, 4 MiB final report. Larger projects need a future partitioned discovery workflow, never silent clipping. There is no runtime execution, tsconfig/package scripts or install from project data. External package/complex dynamic lookup remains visible rather than guessed.

## Explicit preserve rules
Create or review `settings/feature-preserve.json` manually:

```json
{
  "version": 1,
  "enable": [],
  "disable": [],
  "preserve": ["serialized-event-content"],
  "reviews": []
}
```

Enable/disable/preserve IDs are Engine catalog names. For an explicitly reviewed dynamic finding include a review object with `source` (e.g. `assets/scripts/Spawner.ts`), exact `sha256` from report files, `reason`, and nonempty `features` array. Changing a source invalidates the review automatically. Review marks only reviewable findings for that source, not proof of safety. Required roots cannot be disabled; unsupported capability or conflict gives no plan. Imported future content can declare demands in a local `*.feature-content.json` file: `{"version":1,"id":"future-levels","required":["audio"],"preserve":["serialized-event-content"]}`. Existing EV6 capability metadata also contributes roots. This is not signature verification or an authority to download/activate content.

The scanner unions all saved runtime assets and scripts, including disabled components and unused prefabs; editor-only folders excluded. It uses actual authored class IDs and managed graph/variant values, pinned TS AST named imports/aliases/reexports and conservative namespace member lookups. It does not claim TypeChecker proof of every possible dynamic type or package closure; explicit unresolved diagnostics remain. Generic shader include compilation, glTF conversion, runtime reachability and physical asset pruning depend on later FC gates. FC1a validated native scene packet scanner remains independent. No buildQualified or complete=true.
