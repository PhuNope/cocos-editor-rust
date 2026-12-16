# Managed Game Camera stream v1

This extension supersedes the single-image limit in Camera frame v1. Its
initial PNG, render checks, private admission and cleanup remain mandatory.
Rust opts into updates by removing editor-frame.png after successful
admission and decode. Without that acknowledgement the host sends no updates.

The first PNG comes from Chromium's visible canvas screenshot. For subsequent
captures the sealed Camera-only camera-readback.mjs module copies the visible
GameCanvas region at EVENT_AFTER_RENDER before presentation. It reuses one
offscreen surface sized to the initial screenshot in the fixed viewport.

The serial supervisor allows up to 10 capture attempts per second at rest and
30 while controls are held or for 500 ms following activity. Elapsed work
counts towards the interval. File notifications are wake hints only. Timed
checks remain active without notifications. Each capture still requires a
Director advance, Stop check and lease check. The producer skips capture if
a packet is pending. It checks Stop again after capture. It writes exclusively
to editor-live.frame.tmp then renames to editor-live.frame in the same private
control directory. No endpoint is added. Each packet contains exactly

- 8 bytes of unsigned big-endian session ID from the admitted challenge
- 8 bytes of unsigned big-endian Director count sampled before capture
- one PNG subject to the Camera frame v1 budgets (512 KiB, 1024 per side)

Rust rejects non-plain files, a wrong session, a non-increasing count,
counts above 2^53 - 1 and invalid images. Only an exact match with the previous
successfully decoded live PNG in this session can reuse its pixels. A new
Director count still advances the stream. After validation Rust unlinks the
packet to free the slot. An empty slot for 10 seconds fails the stream.
The worker keeps only the newest immutable frame. Only the current Running
session exposes it, so a slow UI skips updates. Stop and failure revoke
display before join. No input, script execution or target frame rate guarantee.
