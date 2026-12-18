# From directive to physical display

The [renderer](https://github.com/sjm42/hopaganda-render/blob/master/docs/rendering.md) owns typography and produces canonical pixels. The [display](https://github.com/sjm42/hopaganda-display/blob/master/docs/firmware-design.md) owns controller encoding, power and physical refresh. This is the shared boundary for the external display milestone. The [BLE link](link.md) defines the service, pairing, check-in greeting and frame transfer. Chunk size and retry timing still await battery and range measurements.

## Inputs and output identity

Resolve the effective directive before layout. A render identity includes visible content, template ID and revision, renderer version, pixel format and physical dimensions, orientation, relevant configuration, fonts, palette and optional branding. Invalidate previous results on any change, including firmware updates affecting rendering. A change in transmission time alone never changes a frame.

Render in logical orientation and transform into a **physical-sized** canvas in the relay. A portrait view on an 800 × 480 panel has a 480 × 800 logical layout but still receives 800 × 480 pixels in the ordinary physical order. The sign performs only panel-specific packing and colour translation.

### Proposed canonical encoding

Freeze with cross-platform fixtures before BLE integration. Top-left origin, rows top to bottom, columns left to right, most significant bits first, new byte on each row. Clear unused low bits of the final byte. Stride is ceiling(width × bits per pixel / 8). Reject overflow and unsupported dimensions before allocation.

| Format ID | Packing | Index meaning | 800 × 480 bytes |
|---|---|---|---:|
| 1 | Mono, 1 bit | 0 white, 1 black | 48,000 |
| 2 | Gray, 2 bits | white, light gray, dark gray, black | 96,000 |
| 3 | Six-colour indexed, 4 bits | 0 white, 1 black, 2 red, 3 yellow, 4 blue, 5 green | 192,000 |

Proposed fingerprint input is one format byte, physical width and height as two little-endian u16 values, then the exact uncompressed pixel bytes. SHA-256 covers this sequence. Format defines palette and packing. Do not include revisions, timestamps outside the pixels, compressed data or controller-specific commands. Two six-colour pixels black then red pack as hex `12`. Reject indices outside the format.

Produce a single zlib-wrapped DEFLATE stream of the pixels, with no preset dictionary. Communicate the format, dimensions, desired revision, fingerprint and bounded lengths separately. Verify exact decompressed length and fingerprint. Reject truncated, trailing, overlong or malformed streams. Fingerprinting detects changed data and is independent of message authentication. See [RFC 1950](https://www.rfc-editor.org/rfc/rfc1950.html) and [RFC 1951](https://www.rfc-editor.org/rfc/rfc1951.html).

## Check-in sequence

1. Relay advertises. Sign wakes on timer or button, discovers its bound relay, connects as BLE central and GATT client, then authenticates. Report ID, configuration and applied revisions, valid local fingerprint or missing-frame indication, battery/power information, last refresh reason and capabilities when needed.
2. Reconcile independent configuration changes. If render inputs are unchanged and a verified local frame matches the known fingerprint, skip rendering and transfer. If needed, render into temporary memory and compare fingerprints. The relay stores input identities and fingerprints, never a cache of rendered frames. It may hold the frame for the current content in RAM while offering it, and renders again after a restart.
3. Identical pixels let the sign acknowledge the new revision immediately, without rewriting pixels or refreshing. A missing or corrupt local frame always requires a full transfer, even at equal revision.
4. Send a bounded complete compressed frame when required. An interrupted or invalid transfer must leave a usable previous frame intact. Release temporary relay memory after transfer. Retry latest state at a future check-in.
5. The sign confirms **transferred** only after verification and durable storage. Disconnect before the lengthy panel operation. Mark **applied** after the panel completes its update and report at the next ordinary check-in. Never infer physical refresh from a broker or GATT acknowledgement.
6. Maintain per-display desired, transferred and applied state. An intervening newer directive supersedes queued work. Complete a physical refresh already in progress. A late report for an older revision cannot roll back a newer applied state.

**Accepted** means the authority or relay persisted a valid desired state. Keep the reporting actor explicit. Physical maintenance redraws need no new revision. Power-up recovery, battery policy and local logs belong to the [power policy](https://github.com/sjm42/hopaganda-display/blob/master/docs/power-management.md).

## Integration checks

Render the same fixtures on Linux and the S3, compare bytes and hashes, then verify colour bars and all rotations on the panel. Exercise equal pixels at a higher revision, corrupt local data, lost connection near transfer completion, a second directive arriving mid-refresh, and an offline maintenance redraw. Measure compressed size and latency separately from panel refresh time.
