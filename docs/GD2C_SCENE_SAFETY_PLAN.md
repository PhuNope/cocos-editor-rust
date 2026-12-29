# GD2c — Scene safety, complete phase
- Versioned scene repository loads exact bounded bytes and SHA-256 together;
  active and parked documents retain the baseline. Named Save / Save All /
  Save & Close compare current bytes to baseline immediately before publishing.
  Missing, changed, corrupt or inaccessible destinations refuse overwrite;
  Save As creates exclusive new file. Same-directory unique staged file,
  write + sync before atomic rename, no delete-and-rename fallback, cleanup on
  injected failure. Check-before-replace is not a CAS against arbitrary
  non-cooperating external renames; no claim of universal transactional locking.
- Poll one open scene per idle project check, explicit Check All; never auto
  reload or silently overwrite. Tab/toolbar/Scene Documents conflict marker;
  File > Scene Safety lists local/disk state and bounded ID-based compare of
  added/removed/changed nodes. Reload Disk requires a reviewed local version
  and observed disk digest; re-read on confirmation, stale edits reject.
  Dirty reload requires a verified recovery snapshot first. Save As Copy
  writes exclusive new file for addressed document without activating it.
- Project/user-local recovery outside assets. One snapshot per dirty document
  per random session, 30-second autosave plus explicit capture; bounded
  size/count, checked schema/hash, no eviction or project-file writes.
  Startup presents recoverable records; recover into fresh untitled tab,
  never overwrite original, retain source until explicit deletion. Successful
  normal Save/intentional Discard removes only that session's own snapshot;
  dirty reload retains its before-reload snapshot. No prefab-stage mutation.
- Test forced pre-publish failure and external rename/change/deletion,
  disk/graph preservation, parked dirty Save All, stale reload, copy,
  recovery persistence across editor sessions/project isolation, corrupted
  snapshot reject, UI route. Code full phase before test/build once, Windows only.
