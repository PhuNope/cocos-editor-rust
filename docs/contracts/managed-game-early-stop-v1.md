# Managed game early Stop — qualification extension v1

Explicit opt-in: append --cancellable after --generic-camera to the existing
live qualification host CLI. Existing fixture and generic-only invocation
remain unchanged. Private control directory may initially contain only
the valid empty plain stop file. Artifact identity and generic scene
validation precede cancellation admission even for a preexisting marker.

At boot checkpoints, a valid empty stop marker permits early return through
the existing browser/server/profile cleanup. In-flight CDP and filesystem
operations are not interrupted and their errors are not suppressed.
After boot-qualified, owner writes the stop marker before closing stdin.
Empty challenge EOF plus valid stop is cancellation; malformed partial or
oversize frames remain failures. Exact valid challenge with matching hashes
may be cancelled before output. The owner must discard any racing ready
response after Stop. After ready, opt-in Stop does not require three further
frames; the original boot/render qualification remains mandatory.
Generic-only qualification still requires post-ready frames.

Exit zero requires successful existing cleanup and a valid stop marker;
no readiness emitted on early return. No cooperative Engine shutdown ACK,
production lifetime, hard cancellation latency or descendant guarantee.
The 20-second post-ready watchdog and fixed readiness protocol remain.
