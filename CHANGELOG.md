# Changelog

## 0.2.0 (unreleased)

- Milestones record the 0.2.0 hardware status. `development/display-ota.md` describes display firmware updates
  through the relay over BLE.
- Link display firmware: requests `Firmware` (4) and `FirmwareFetch` (5), response `Firmware` (6) with version,
  package length and digest; start reason 5, maintenance. Hand-derived vectors.
- `firmware` module: the `HGFW` package of 64 KiB zlib blocks behind a header, with a hand-built header vector, and
  the ESP-IDF application descriptor reader. `hopg-cli pack-firmware IMAGE PACKAGE [MODEL]` builds one.
- Draft BLE link v1 (`link` module, `docs/link.md`): GATT service, passkey-entry binding, Hello/Welcome check-in,
  hand-derived vectors. Enrollment and security docs now specify passkey entry instead of matching numbers.
- Link frame transfer: `Sync`/`Offer`/`Current`, `Fetch`/`Chunk` of at most 480 bytes, `Stored`/`Ack`, `Stale` reject,
  256 KiB stream limit, hand-derived vectors.
- Link `Hello` ends with the relay signal strength the display measured (optional i8 dBm, −127 to +20), so the
  relay knows both directions of the link.
- Link `Welcome` ends with the relay's calendar time (optional u64 milliseconds), so displays without network time
  can set their clock from their bound relay.
- Templates 2–5 on the wire and in JSON: Announcement, Wifi, TextQr and Information (at most 64 pairs), with
  hand-derived vectors. `Operation` serializes in the relay's directive shape; `json::operation` and `json::values`
  serve editors.

## 0.1.0

- Linux `hopg-cli` for full records, size, standalone MQTT publishing and report observation.
- Portable v1 codec for PlainText, RemoveOverride, Blank, reports and heartbeats, with optional content JSON.
- Target checks, managed revision comparisons and standalone replay decisions. Exact vector and invalid-input tests.
- Shared architecture, wire vectors, MQTT, enrollment, security and delivery specifications.
- Implementation milestones, contributor handoff prompts and independent review guides.

No tagged release yet. This repository versions independently of the wire protocol.
