# Application protocol

**Draft v1 for review.** The state semantics are agreed. The numerical assignments, byte order within the example schema, initial limits and vectors below are proposed for the first implementation. Verify them against independently encoded fixtures before declaring interoperability. No release has established a wire ABI.

## First portable implementation

Implement categories 0–2 with PlainText (ID 1, revision 1), RemoveOverride and Blank. The assigned numbers below
are the development checkpoint for this subset. Keep rich templates and other categories reserved. The strict
decoder rejects unsupported template ID/revision pairs. A future pending store may preserve a complete bounded
record separately. Never treat a malformed known template as an opaque success.

Use shortest varints, including for string lengths. Reject overlong and overflowing values. The maximum complete
application record is 4,096 bytes on both encode and decode. Compare validated records byte-for-byte at equal
managed revisions, including the optional timestamp. For standalone no-op detection compare the target and
operation with all typed values, excluding revision and timestamp. Preserve literal UTF-8 bytes.

## Boundaries

```text
transport framing → optional application security envelope → one Postcard message
```

MQTT supplies the message boundary. REST and friendly MQTT inputs are adapters. LoRa framing is deferred. BLE transfers pixels under a [separate contract](rendering.md). The optional security envelope becomes required for the planned managed security profile once validated. Keep transport topics, keys and route metadata out of the application record.

Use [Postcard's wire specification](https://postcard.jamesmunns.com/wire-format). No COBS, extra length prefix, implicit checksum or padding in a complete application payload. Reject trailing bytes. Preserve declared field order. Unsigned integers wider than eight bits and enum indices use Postcard unsigned varints. Signed wider integers use ZigZag then varint. Byte arrays have fixed size. Strings have a varint UTF-8 byte count followed by exactly those bytes. Options use 0 for absent or 1 followed by the value. No platform-sized fields.

| Field | Type and meaning |
|---|---|
| Version | u8, initially 1. Check before decoding the rest. |
| Category | Enum index. Freeze variant order. |
| Body | Category-specific fields below, in listed order. |

| Index | Category | Scope |
|---|---|---|
| 0 | Content | Full desired state, removal or blank |
| 1 | Report | Acceptance, transfer, application or diagnostic result |
| 2 | Heartbeat | Device health |
| 3 | Configuration | Reserved for independent display and relay settings |
| 4 | Management | Reserved for approval, association, revocation and rekey |
| 5 | Maintenance | Reserved for authorized maintenance actions |

Reject unimplemented categories. Reserved values do not authorize actions or specify payloads. Version future incompatible changes explicitly. A new Rust enum variant must never silently renumber existing ones.

## Content body

| Order | Field | Encoding |
|---|---|---|
| 1 | target | Variant 0 = relay default, 1 = individual display. Each followed by a fixed six-byte ID in printed order. |
| 2 | revision | u64, positive and strictly increasing for the target under its authority |
| 3 | issued_at | Optional u64 UTC Unix seconds of meaningful change. Omit if unknown. |
| 4 | operation | Variant 0 = Set, 1 = RemoveOverride, 2 = Blank |

`Set` carries `template_id: u16`, `template_revision: u16`, then its typed fields. Revision 1 layouts are proposed below. Start with plain text and control operations. Add rich layouts alongside the renderer. No additional content tag is needed when the template ID selects the schema.

| ID | Template | Ordered fields |
|---|---|---|
| 1 | PlainText | text |
| 2 | Announcement | title, body, optional footer |
| 3 | Wifi | SSID, passphrase, optional heading, optional network label, optional password label, optional scan instruction, show_logo boolean |
| 4 | TextQr | body, literal QR text |
| 5 | Information | title, bounded sequence of pairs of label and value strings |

All text fields are strings. An absent label selects the template default. SSIDs, passwords and QR text are literal. Use booleans encoded as 0 or 1. Unknown templates can be retained as pending opaque **bounded application records** when the outer header is supported. Never execute or interpret unknown data. Downloadable layouts and their schemas are deferred. No arbitrary binary content, file uploads, language identifier or deltas.

`RemoveOverride` has no further fields. For a display, resume inheritance. For a relay, remove its default and resolve the configured welcome or identification screen. `Blank` is a persistent explicit empty screen. Neither removes enrollment. A zero-byte MQTT publication is never a clear directive.

For standalone inputs, topic and target must agree. An upstream publisher's revision belongs to its input stream. Normalize to the local authority's revision before persistence. In managed mode Politburo supplies the authoritative per-display revision. See [MQTT](mqtt.md).

## Reports and heartbeats

Proposed minimal wire bodies for the CLI and initial telemetry. Expand under version control once the portable library exists.

| Category | Ordered fields |
|---|---|
| Report | reporting relay ID (6 bytes), target (as above), revision (u64), result (enum index) |
| Heartbeat | relay ID (6 bytes), uptime seconds (u64), optional RSSI in dBm (i8), enrolled count (u16) |

Report result indices are 0 accepted, 1 transferred, 2 applied, 3 rejected, 4 pending template, 5 render failed. A rejection with no trustworthy target or revision is a local diagnostic. Never acknowledge unauthenticated data. A relay-default report acknowledges durable acceptance only (result 0, reporting ID equal to the target ID). Report revisions must be positive. Separate report topics or a complete status snapshot must preserve the last applied revision across later acceptances.

Extend with capabilities, refresh reason and telemetry before enabling external displays. Use integer seconds, millivolts, signed dBm, percent and explicitly scaled integer quantities. Configuration has its own persistent revision. Device identity is six raw bytes, API/topic spelling is twelve lowercase hexadecimal digits, with leading zeros preserved.

## Reference vectors

These are hand-derived examples for the proposed schema. Spaces separate bytes. Relay ID `001122334455`, initial version 1. The first example sets the relay default to `Hi` at revision 1 without a timestamp.

| Meaning | Hex bytes |
|---|---|
| Set PlainText | `01 00 00 00 11 22 33 44 55 01 00 00 01 01 02 48 69` |
| Set `Å` at revision 128 | `01 00 00 00 11 22 33 44 55 80 01 00 00 01 01 02 c3 85` |
| Remove default at revision 2 | `01 00 00 00 11 22 33 44 55 02 00 01` |
| Blank display `aabbccddeeff` at revision 3 | `01 00 01 aa bb cc dd ee ff 03 00 02` |
| Relay accepted first example | `01 01 00 11 22 33 44 55 00 00 11 22 33 44 55 01 00` |
| Heartbeat, uptime 300 s, RSSI −55, zero signs | `01 02 00 11 22 33 44 55 ac 02 01 c9 00` |

The first vector maps to this full-record JSON form. Use the same shape for control operations with
`"operation": "remove_override"` or `"operation": "blank"` and omit both template fields and `values`.
Use exactly one target key, `relay` or `display`. An absent or null timestamp means unknown.
The standalone REST editor and MQTT `/set/json` submit authoring data instead. Their adapter supplies the
target from the route and the local authority assigns revision and timestamp. A partial editor request is
never a complete wire record.

```json
{
  "version": 1,
  "category": "content",
  "target": {"relay": "001122334455"},
  "revision": 1,
  "issued_at": null,
  "operation": "set",
  "template_id": 1,
  "template_revision": 1,
  "values": {"text": "Hi"}
}
```

Decode every vector and compare re-encoded bytes. Test truncated tails, a trailing byte, unsupported version, wrong target, corrupted UTF-8, unknown operation, zero revision and varint overflow. Do not generate the expected bytes with the same encoder under test.

## Limits and failure behaviour

- Aim for **128 bytes including the application header**, before protection and framing. Report encoded size to authors. There is no 128-byte Wi-Fi rejection rule. See [radio limits](lora.md).
- The initial Wi-Fi hard cap is 4,096 encoded application bytes. Advertise the actual limit. Bound outer transport and protected lengths separately. Initial editor defaults are 16 KiB HTTP JSON, 4,096 bytes per decoded string and 64 pairs per list, still subject to the total encoded limit. Check lengths before allocation, including after unescaping. Reject nested or oversized collections. Backup, OTA and BLE frame limits are separate.
- Validate sender privileges, version, target, limits and structure before replacing durable content. Ignore lower managed revisions. A repeat with identical bytes is idempotent. Equal revision with conflicting content is an error. Re-report current state when useful.
- New valid desired content may be pending while the previous successful state remains visible. Report why. Keep the last usable directive where necessary, never a rendered frame cache. On rendering failure do not advertise the failed revision as applied.
- For logical equality exclude delivery metadata. Include all visible values. A changed template, asset set, orientation, configuration or renderer can invalidate output without a content change. Pixel equality is defined in [rendering](rendering.md).
- A flash write failure is an error. Reconnects, retries and resets must not revert a successful durable submission. Use independently versioned persistent records. Never use a content revision as an encryption nonce.
