# FC2 Feature Build Profiles (advisory)

In Windows Editor, open **Project Settings → Feature Build Profiles (FC2)** or **Build → FC2 · Feature Build Profiles**. The panel uses the same trusted Engine host as [FC1](FC1_FULL_PROJECT_DISCOVERY_GUIDE.md): COCOS_FEATURE_PLAN_TOOL pointing to Engine scripts/feature-clipping/plan-project-cli.mjs, COCOS_SEMANTIC_NODE and COCOS_SEMANTIC_TYPESCRIPT (pinned TS 5.8.3). Click Load / refresh Engine catalog. Add a named profile, rename by editing its ID/name, duplicate into a new ID or remove from the detached draft. Use Save profiles; this atomically saves settings/feature-build-profiles.json with a checked revision. Reload explicitly discards draft; no existing output is removed.

Select target OS/backend, architecture/distribution, Debug/Release and template (Custom, UI only, 2D lightweight, 2D lit, 3D, VFX compute). Quality metadata is a separate tier, render scale %, particle/texture budget. These are planning fields, not active renderer settings. Target descriptors are Engine catalog candidates, not evidence of support. No Rust duplicate dependency table. Set a feature to Auto, Enable, Disable or Preserve. Template and global authoring rules retain their roots even if you try to disable one. A disabled required dependency or unavailable compute/remote capability reports conflict instead of silently changing the profile. Tree shows mandatory/required/dependency/enabled/preserved/disabled/unsupported and feature witnesses. Not-requested does not mean safe to strip.

Save All, then Evaluate draft against saved project. Engine captures actual conservative full FC1 union, not candidate reachability, and global explicit source policy (including remote content and reviewed dynamic roots). Each receipt records canonical profile, catalog/schema/tool hashes, exact FC1 fingerprint, effective roots, plan and reason chains, conflict and cache key. Copy JSON; Verify snapshot freshness recomputes exact data and rejects changes to the profile, assets, Engine catalog or tool. No build or cache is reused automatically. Verify again after source changes.

Select clipping intent only for a saved, verified, non-conflicting plan. **Build/Browser/Game Preview and GD15 queue reject an active FC2 intent** until physical FC3 qualification; no default fallback. Clear clipping intent explicitly to use independent existing builds. Authoring-only Scene3D/material previews remain independent. Saving/editing a profile does not activate it. Architecture/quality/distinct target selection never implies real platform qualification.

CLI (saved profiles only):
```powershell
& cocos_editor_rs.exe --feature-profile-catalog
& cocos_editor_rs.exe --feature-profile-plan D:\MyGame ui-preview
& cocos_editor_rs.exe --feature-profile-plan D:\MyGame ui-preview <expected-cache-key>
```
Plan CLI outputs advisory compact JSON, nonzero on stale or malformed input. Conflicts produce a structured plan:null with full diagnostics. Never use a profile receipt as permission to build or publish. FC0b/FC3 module mapping and physical output, FC4+ pruning/measurement/device qualification remain separate. No release/tag.
