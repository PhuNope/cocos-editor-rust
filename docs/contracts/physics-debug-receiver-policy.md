# Runtime physics debug receiver admission policy

This is an Editor resource policy over the unchanged CPD1/v1 stream, not a
new wire protocol or a negotiated capability. Each admitted connection
starts with two full token buckets. The monotonic clock refills continuously:

| Budget | Refill per second | Maximum burst |
| --- | ---: | ---: |
| Complete frame headers | 30 | 8 |
| Claimed framed bytes | 32 MiB | 4 MiB |

The 4-byte length prefix is included in byte cost. The receiver first checks
the existing 1..2 MiB payload limit, then charges both buckets before
allocating/reading the payload or decoding JSON. Insufficient credit in
either bucket is a terminal RateLimited(Frames/Bytes) error. Do not drain
the denied payload, delay the decoder, silently drop packets or reconnect
automatically. The worker publishes a terminal failure with empty geometry.
Reconnect requires a fresh explicitly launched session as before.

These are burst-tolerant per-connection application limits, not a hard
rolling-window rate, process-wide quota, network bandwidth cap, or CPU
benchmark. OS socket buffers may already contain data. The current sender
default is 10 sampling attempts/s with no catch-up; at high line counts,
30 attempts/s can exceed the independent byte budget. Runtime hosts must
reduce sample rate/geometry budget as appropriate; there is no negotiation,
acknowledgement or adaptive rate control yet. Existing admission/read
deadlines, cancellation, strict wire validation and one-frame mailbox
remain unchanged.
