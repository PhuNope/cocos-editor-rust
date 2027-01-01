# FC8 — Production packaging (local, Windows Editor)

1. Save a Release export preset, evaluate the WebGL2/browser/static-web Feature Profile, then **Build Clipped Selected Presets**.
2. Review the result in Build > GD15 Export Presets & Build Queue. The FC8 matrix shows eight candidate targets, SDK path discovery and unqualified device state. A configured path is not a versioned native SDK or device qualification.
3. Click **Package FC8 (local)** on that exact completed clipped Release row. The worker revalidates the published outer receipt and every file, selected compiler, declaration and resource/installed ABI, release flags, capability closure and absence of debug/legacy artifacts.
4. The independent local package is `build/production/<preset>/game/`; `package.json` binds exact receipt, payload size, logical/physical features, compiler + Engine identity, data-delivery policy and candidate status. It is not an uploader or installer. The previous package is kept on a failed candidate/readback. A stale `.<preset>.fc8-publish` directory is a manual recovery barrier; inspect stage/previous/failed before removing anything.
5. For offline Ed25519 signing use the trusted Engine CLI, never put the private key in a project or package:
   `node scripts/feature-clipping/production-package.mjs package <absolute source> <absolute destination ending in preset ID> <preset ID> <exact receipt SHA256> [private.pem]`
   Then verify with `node scripts/feature-clipping/production-package.mjs verify <package> <exact manifest SHA256> [trusted SPKI public-key SHA256]`.
   Independently obtain the pins. An embedded public key alone is not trust. Changing signing identity or mixing signed/unsigned outputs requires a new destination; existing output will not be replaced. Unsigned packages are integrity-only.
6. Run the game directory locally using its existing launcher; no publication to any remote service. This isn't a certificate that the arbitrary project's behavior, SDK, GPUs or shipping devices passed. No native adapter, WebGPU, executable hot update or store distribution is enabled by FC8.

No automatic tag, release, deploy, entitlement, platform code-signing/notarization or native packaging. Editor Windows x64 only.
