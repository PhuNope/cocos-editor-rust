# Managed game artifact receipt — v1 (PH2e.3a)

Status: Rust private-stage adapter and consistency verifier implemented. No
actual compiled game producer, browser launch, boot handshake or runtime claim.
The trusted producer callback must finish all writes before returning.

Stage root has exactly assets/ and game-receipt.json. Receipt written last using
create-new, never overwritten. Required nonempty files inside assets/:
index.html, game-entry.mjs, scene.json (exact independent native export),
config.json. Other files are allowed within the exact receipt inventory.
These names are structural requirements, not proof of executable semantics.

Receipt JSON has version: 1, kind: "managed-game-runtime", files: array of
{path, bytes, sha256} sorted by relative path, exact lowercase SHA-256 of bytes.
Reject unknown fields, duplicate or reordered records, missing/extra files,
mismatching length/hash, other receipt purposes, wrong scene even if resealed.
Receipt SHA-256 covers exact raw receipt bytes; scene SHA-256 covers the
independent expected bytes. Neither digest is a signature.

V1 limits: 4096 files, 8192 entries, 16 directory levels, 240 ASCII path bytes,
32 MiB per file, 128 MiB total, 2 MiB receipt. Lowercase ASCII alphanumerics,
dash, underscore and dot; no leading/trailing dot, Windows device stem, links,
nonregular files or empty directories. This deliberately conservative subset
may require a future asset name mapping; never silently normalize collisions.
Read bounded regular files from a trusted stable stage, not hostile filesystem
sandboxing. No hard I/O latency/disk quota or concurrent mutation guarantee.

The adapter creates an owned temporary directory, invokes the producer with
only its assets path, checks cancellation and independently supplied scene
bytes, seals, reloads and verifies, drops the directory and returns read-only
detached bytes plus GameArtifactIdentity. Producer is trusted not to write
elsewhere; no ordinary build output publication in this adapter. Temporary
cleanup is best effort. No credentials or receipt are included in served assets.
Future real producer must compile scripts/Engine/assets/config, independently
export the scene, qualify actual game init/activation/render readiness and
bind verified identity to the managed lifecycle. Legacy Web Build and physics
diagnostic outputs are not game-ready artifacts.

## Trusted Engine stage adapter (PH2e.3b.2)
The bounded initial profile uses independent native export from BuildSnapshot and a controlled explicit Node/Engine child with an exact mirrored [stage contract](managed-game-stage-v1.md). Compare config version/profile/design and existing compiled module entry against detached receipted bytes. No readiness claim, project build publication or support for scripts/assets/physics yet.

## Explicit Camera profile (PH2e.4a.3a)
The default stage remains component-free. Explicit SingleCamera selects the exact mirrored camera extension contract and independently exports the authored scene. Verify the selected profile and design after receipt reload; do not accept an artifact for the other profile. No browser readiness evidence.
