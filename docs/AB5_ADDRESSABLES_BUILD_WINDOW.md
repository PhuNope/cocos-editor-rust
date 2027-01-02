# AB5 Addressables Build Window (Windows)

Open Assets → Addressables, or Asset Bundles → Open Addressables Build Window.
The Unity-style window has detached project-owned Groups/Assets and Inspector,
pack profiles and actual local build actions. The original GD15 loose build,
dependency report, and BundleStore v1 migration are unchanged.

* Add selected folder as group; assign declared dependencies; remove definition
  without deleting source. Select a group and addressable asset, edit its
  address/labels and Apply entry to draft. Collect by kinds and address rule;
  existing UUID addresses are not silently renamed. Save persists the versioned
  settings; Discard reloads them. Stable Asset DB identities required for entries.
* Clone/select/remove named profiles, package ID, generation, Debug/Release,
  selected groups (empty = all), policies, Per Bundle default, Pack All name
  or Custom. Drag a group onto an archive, or select and click archive to move
  membership. Groups not assigned to custom archive get separate .data.
  Clear grouping explicitly before switching modes. Invalid/duplicate/mixed
  scope or undeclared dependency is rejected by the checked planner.
* Analyze saved shows advisory source bytes, logical & planned physical archives.
  Save first. A fresh checked Analyze binds the actual build snapshot, not
  a stale editable JSON report.
* Choose a saved normal GD15 WebGL2 export preset (startup scene and mode),
  evaluate the corresponding clipped FC2 feature profile. Build Content and
  Build Player run the actual native Editor Build Queue, stage GD15/FC4/FC5
  runtime and physical resource closure, then AB2 .data / AB4 archived player.
  Addressables selected groups + main + address/label roots and dependencies
  are used in the detached export; the stored GD15 preset is not rewritten.
  Existing FC6 loose measurement caps still apply to staging; FC6 comparison
  or full-baseline presets are not valid AB5 candidates.
* Content output is build/addressables/<preset>/<profile>/content/content.
  Player output is build/addressables/<preset>/<profile>/player/game, with
  actual .data under game/content. Outer ab5-report.json pins exact archive
  and player receipts, mode, configuration, scene/export source, measured
  archive sizes and player inventory bytes. No loose staging remains.
* Inspect previous player verifies the exact bytes and picks an unsigned
  local report pin; Packed Preview uses that **same** AB4 candidate, not
  the loose Preview path. It opens a visible trusted Node loopback server
  (close console or Ctrl+C to stop) and default browser on Windows.
* Update Previous (local) requires same preset/profile/package, independently
  selected previous report pin and strictly higher generation. It builds and
  verifies a new player, reports archive reused/new/changed/removed bytes.
  This is a local replacement and analysis, not CDN deployment, delta patch,
  executable update, signing, remote content, or AB6. PackAll embeds the
  generation in catalog and therefore may require an entire-file download.
* Cancellation with Build Queue control, detached source/settings/feature
  recapture before publication, exclusive same-volume stage, independent
  Rust archive hash verification and Engine receipt/readback before and after
  rename, rollback when final readback fails. Existing arbitrary output is
  never replaced. Previous packed output survives stale inputs or cancellation.
* Runtime uses the AB4 managed camera/UI/material/effects/audio packet path.
  Raw addressable source entries remain raw; arbitrary native imported scene
  or authored TS gameplay compilation is not implied (AB4 explicit imported
  object-table adapter, EV5, M5/M6). AB6 remote updates and AB7 qualification
  remain separate. No non-Windows Editor work.

## Engine host and verification

`ab5-build.mjs stage <sealed-export> <source-pin> <canonical-AB1-request> <empty-owned-stage> <content|player|update-previous> [previous-root previous-pin]`
is a detached stage worker, not a publisher. `verify/serve/preview <root> <report-pin>`
recheck all files. Content and Player for an identical request produce the same
physical .data hashes; browser Build/Preview serve the same exact player.
`ab5-demo.mjs` reproduces all three modes from an independently pinned actual
compiler export; `ab5-browser.mjs` verifies identical actual Chromium frames,
data request counts, archive source and runtime hashes, no loose resource
fetch. Native Windows gate additionally queues actual saved project builds
through the Editor worker, update, cancellation/staleness and real UI tests.
