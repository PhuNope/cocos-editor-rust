# Managed Web export v1 (GD15)

Explicit Editor Build preset exports one saved native managed scene, with current
project defaults, Web/HTML5 WebGL2 only. Existing stage command accepts optional
trailing `--export-release` for compressed Engine compilation; no flag leaves the
existing uncompressed build unchanged. No project script execution or automatic
deploy. A resource manifest lists optional explicitly selected GD4e bundles and
declared transitive dependencies as raw UUID-addressed files; this does not
activate a new Engine AssetManager. Runtime assets remain independently bound by
the managed producer.

The staged output includes index.html, scene.json, config.json, game-entry.mjs,
producer artifacts, resource-manifest.json, export-server.mjs and run-web.cmd.
The sorted SHA-256 export-receipt.json seals all other files (path, byte length,
digest), includes version=1, target=webgl2, total_bytes and input digests. The
launcher validates the exact inventory, holds bytes in memory, binds fresh
127.0.0.1 port and serves only literal sealed GET/HEAD routes and exact Host;
no arbitrary disk serving or directory listing. It is a local development
launcher, not production HTTP infrastructure or a signed release. Static
deployment requires hosting at an HTTP origin root, excluding launcher files
as appropriate. No automatic external hosting.
