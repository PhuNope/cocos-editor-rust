# Physics debug private launch bootstrap v1

A trusted Editor host creates a single-use loopback listener and obtains 48
bytes from the operating-system CSPRNG: 16 bytes of session identity and 32
bytes of bearer token. Neither is derived from the other. Failure to acquire
entropy or bind aborts startup. The launcher reserves the direct child's
stdin for exactly 54 bytes followed by EOF:

- 4 ASCII bytes CDB1
- 2-byte unsigned big-endian nonzero TCP port (IPv4 127.0.0.1 only)
- 16 raw session bytes (encode as 32 lowercase hex for JSON packets)
- 32 raw bearer bytes (encode as 64 lowercase hex for CPD1 preamble API)

No secret command-line argument, environment variable, project file, URL or
log is needed. The child must be an already trusted executable and read this
bootstrap before connecting. The launcher does not validate executable
provenance or sandbox the child. No secure memory zeroization guarantee, TLS,
OS peer attestation or protection from hostile processes with access to the
host's memory/pipes. The adapter owns the direct child and unclaimed listener;
a worker must separately own any accepted connection. Do not run blocking
launch/read/teardown on the UI thread. No automatic game preview integration
or browser transport in this slice.
