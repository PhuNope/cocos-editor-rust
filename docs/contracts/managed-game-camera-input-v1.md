# Managed Game Camera input v1

This extension enables input on the live single-Camera view. Only the
current admitted Running session receives input. Click the visible image to
capture. Escape, a click outside, pointer loss, window or panel focus loss
and a hidden Game panel reset held controls. Stop releases held controls
before pausing and discards unconsumed input with the session.

One Rust worker publishes editor-input.tmp exclusively then renames it to
editor-input.json in the private launch control directory. The one consumer
unlinks the file after processing. One packet may wait on disk and 16 more
events in memory. Coalesce consecutive moves and reset on overflow. No I/O
on the UI thread. No HTTP input endpoint.

Packets are UTF-8 JSON up to 2048 bytes. Fields are session (decimal string
from the challenge), sequence (safe integer starting at 1, consecutive) and
events (1 to 16). Validate the whole packet before dispatch. Events have a
type field and exactly the following payloads.

- move uses x and y, unsigned integers 0 through 65535 from top left of the
  displayed image. Map onto the visible canvas clip in CSS pixels.
- button adds down (boolean) to x and y. Primary mouse button only.
- key uses down (boolean) and code from KeyW, KeyA, KeyS, KeyD, ArrowLeft,
  ArrowRight, ArrowUp, ArrowDown and Space. No repeats or text.
- reset has no payload. Release all pressed keys and the held mouse button.

Use only the selected Chromium target on its private pipe. The host owns
the allowlist. The editor-input-ci check observes Cocos input events before
Stop releases anything. No project-controlled commands or gameplay scripts.
