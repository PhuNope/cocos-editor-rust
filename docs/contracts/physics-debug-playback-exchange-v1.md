# Physics debug playback exchange v1 — candidate

Scope: explicit continuous authored physics-only preview; not enabled in the existing runtime or finite modes. This contract defines a distinct future authenticated same-origin HTTP route `POST /__cocos_debug/physics-2d/v1/playback`. The session ID is correlation, never authentication. The adapter must reuse the private bootstrap bearer for that session, canonical IPv4 loopback Host/Origin, strict duplicate/header/body validation, existing request deadline and a separate bounded control request budget; deny unauthenticated requests before body or ledger mutation. No CORS, cookies, referrer, redirects, credentials in URLs/assets, arbitrary commands or global command sink. No changes to the existing frame protocol. The route must be enabled only by an explicit compatible control-capable preview, after its first authenticated frame.

## Wire

Strict JSON objects, UTF-8, max 1024 bytes each, version 1, exact lowercase 32-hex session. Unknown fields, unknown kinds, duplicates and invalid types reject. Command sequences are independent of frame sequences, positive u32 starting at 1, consecutive, no wrap. Completed steps are nonnegative safe integers (max 9007199254740991).

Browser poll:
```json
{"version":1,"kind":"physics-playback-poll","session":"0123456789abcdef0123456789abcdef"}
```
Server response: 204 empty for idle, or 200 JSON:
```json
{"version":1,"kind":"physics-playback-command","session":"0123456789abcdef0123456789abcdef","sequence":1,"command":"pause"}
```
Browser execution acknowledgement (separate request, before any subsequent tick/poll):
```json
{"version":1,"kind":"physics-playback-ack","session":"0123456789abcdef0123456789abcdef","sequence":1,"state":"paused","completedSteps":42}
```
Server returns 204 empty only after accepted acknowledgement. Responses must be no-store, with exact content type/length for JSON and no credentials. A command is never redelivered. Browser must serialize poll, apply and ack; no solver tick between apply and ack, no retries on ambiguity. Maintain existing authenticated geometry sampling while paused to preserve idle liveness; control traffic must not extend geometry expiry.

## Ledger

Exactly one pending slot, queued or dispatched. Deadline 2 seconds from enqueue (not extended by poll or ack). Only Pause from Running, Resume/Step from Paused. Local invalid requests or busy do not mutate ledger. Confirmed state changes only on correctly correlated execution acknowledgement: Pause returns paused and nondecreasing completed steps; Resume returns running and unchanged steps; Step returns paused and exactly one additional completed step. Initial Running/0 is a lower bound, not live telemetry. Counts refer to successful synchronous fixed-step callbacks, not transactional solver state. A poll while awaiting ack, unsolicited/duplicate/wrong ack, malformed authenticated packet, expired command, solver error, ambiguous response write or Stop/disconnect is terminal: revoke pending and confirmed state, close session, clear geometry through worker cleanup; never retry or infer execution from successful send. The transport must not publish an accepted acknowledgement to the UI before its response write succeeds. A fresh session requires fresh credentials and ledger.

## Implementation status

Rust application ledger and strict inbound codec implemented with unit regressions. HTTP route/authentication, browser peer, distinct control capability/receipt admission, worker integration, actual Chromium execution/ack and UI controls are pending. This document alone does not activate the protocol.
