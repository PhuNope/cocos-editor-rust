# GD4a · Stable Asset UUID and metadata repair

Use one versioned project metadata index `settings/asset-identities.json`
(atomic checked write, legacy URL UUID preserved at migration); do not edit
Cocos runtime .meta UUIDs. Open/scan stays read-only to preserve portable
launcher immutability. Explicit migration registers current assets (folders
included, synthetic assets root remains deterministic). Missing registered
paths plus new paths require explicit reattach, never infer rename by filename
or content. Duplicate UUIDs remain a diagnostic; explicitly choose which asset
keeps the ID and allocate a fresh ID for the other. A new asset whose legacy ID
is already held by a moved asset is registered with a new ID only on explicit
migration. Malformed metadata fails closed; no overwrite or auto-repair.
Editor rename/move registers before transfer, remaps descendants in one index,
moves opaque adjacent Cocos .meta unchanged when present, rejects occupied
destination, self/cycle/root, open scene/stage, busy runtime, symlink/reparse
paths; rollback source/sidecar on index publish failure. External folder repair
is exact prefix reattach with matching existing descendant kinds, no source move.
No auto-migration on startup. Legacy project asset IDs unchanged until migration.

All runtime ID lookup paths (mesh/sprite/material/renderer, native prefab
catalog, asset URL export map and project shader material identity) validate
against the same metadata index, preserve existing runtime node UUID contract
and Cocos effect UUIDs. No change to serialized scene reference type, no scene
rewrites, no automatic repair of arbitrary external source import paths.
Asset Identity panel reports tracked/untracked/missing/collision, explicit
migrate, repair or move; no destructive automatic orphan deletion.
Test migration read-only preflight, rename/move folder and cold reopen with
references, collision/orphan explicit repair, invalid metadata, no overwrite,
actual native export/prefab paths. Windows Editor only; full phase test/build
after implementation, push both main, no release/tag. GD4b next.

After first migration, new files created by Editor are registered explicitly
as part of creation. External new/untracked files block identity admission
until Migrate/Register or reattach. Explicit retirement of a missing path
keeps its UUID tombstoned, so a replacement at the same URL cannot inherit
old references. Metadata index snapshot is checked before build publication.
