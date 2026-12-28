# Changelog

## 2.5.0 (2026-12-28)

- Dependency updates.

## 2.4.1 (2026-12-27)

- Dependency updates.

## 2.4.0 (2026-12-25)

- Display imports, pairing requests and retained approvals can carry a BLE bond mark. A replacement bond needs its
  own approval. Update Politburo first, then bridges, then remote relays.
- Document the eight persistent remote enrollments allowed per bridge. Revocation frees a slot, and restoring a
  revoked identity requires direct enrollment and fresh operator approval.

## 2.3.0 (2026-12-23)

- `LinkStatus` carries both directions of a LoRa link: `remote_rssi_dbm` and `remote_snr_quarters` say how the remote
  relay hears its bridge. Politburo of earlier versions refuses them: update Politburo first.

## 2.2.0 (2026-12-23)

- `PowerTimes` on the BLE link: a display tells since when it runs on battery and when the battery was last full.
  Relays of earlier versions refuse it, which displays ignore.
- `DisplayStatus` carries the same as `battery_since_ms` and `full_ms`. Politburo of earlier versions refuses them:
  update Politburo first, then a bridge, its remote relays and the displays.

## 2.1.0 (2026-12-23)

- `EnrollmentRequest::remotes`: a bridge names its remote relays, with their settings and displays, when it asks to be
  enrolled. Such a request may have 128 KiB (`Validate::MAX_BYTES`), enough for 8 remote relays with 64 displays each.
- `WifiSource::Override` also covers an override made on the relay's own page. It is undone if it does not reach
  Politburo, as a central set is.

## 2.0.0 (2026-12-23)

The BLE link and the managed protocol keep version 1: relays and displays with earlier versions go on working.

- `hopg-cli move-storage` fits a relay's storage into a partition of another size, and `hopg-cli partition` finds a
  partition in a partition table read from flash. The relay's `./flash` uses both.
- A display package is at most 5 MiB less 4 KiB and a relay image at most 5 MiB, as in the relay's new flash layout.
  Package state `no_room` in `relay/R/status` says that a relay has no place for a display package.
- [Remote relays over LoRa](docs/enrollment.md#remote-relays-over-lora): `RemoteList`, `RemoteEnrollment`,
  `RemotePairing` and `RemoteReply` for the device routes under `/device/v1/remotes`, `RelaySettings::wifi_local` for a
  relay that keeps its own Wi-Fi, and `RelayStatus::link`. Older relays and Politburo refuse the two fields, which only
  occur with remote relays.
- Firmware for remote relays: `RelaySettings::downloads` has their download token and the Service Wi-Fi, a network that
  is there only during a visit. Displays get it after the relay's own profiles. Package state `waiting` says that a
  relay has no Wi-Fi to fetch a file over.
- `firmware::fits`: a display package for the E1002 is for the E1001 too. One image finds out which panel it drives.
- `PUT /device/v1/remotes/{relay}/backup` takes a remote relay's backup from its bridge.

## 1.6.1 (2026-12-23)

- Fixed the time zone field in Firefox: it searches and shows only an option's text, which was the POSIX rule, so typing
  `Helsinki` suggested nothing. The text is now the name. The line under the field also recognises a city alone.
- A time zone field can name the rule an empty value stands for in `data-zone-default`; without it that is UTC.

## 1.6.0 (2026-12-21)

- `settings::ZONES`: the 488 tz database zone names under the continent and ocean areas, canonical and backward
  links, each with its POSIX TZ rule, from tzdata 2026f (`settings::TZDATA`). `zone_rule` resolves a name, ignoring
  case and surrounding space, or a city alone such as `Tallinn`; `zone_names` lists the zones that follow a rule.
  Every rule passes `valid_time_zone`. The wire still carries rules only.
- `settings::zones_script`: the browser list the relay and Politburo serve as `zones.js`. It fills each
  `<datalist data-zones>` with the names and writes the cities that share a field's rule into its
  `data-zone-hint` element.
- `cargo run --example zones -- /usr/share/zoneinfo > src/settings/zones.rs` regenerates the table from a newer
  tz database.

## 1.5.0 (2026-12-21)

- Remote display pairing. `relay/R/command` carries `RelayCommand` from Politburo, not retained, with a request
  number and an expiry at most five minutes after issue. `Command::Pair` opens the relay's pairing window with the
  display's passkey, `Command::CancelPair` closes it. `PairingCode` hides the passkey in `Debug` output.
- `relay/R/command/reported` carries `CommandReport`: opened, failed, enrolled, closed, expired, cancelled or refused
  with a reason.
- `PairingRequest.request` names the command whose window the display enrolled in, so Politburo can approve it.
- `RelayStatus.features` lists optional managed features; `FEATURE_REMOTE_PAIRING` is `remote-pairing`.
  `RelayStatus` and `PairingRequest` refuse unknown fields, so update Politburo before relays that send them. Rust
  callers constructing either struct supply the new fields.

## 1.4.0 (2026-12-21)

- `RelayStatus.address`: the relay's IPv4 address on its Wi-Fi network, optional. `RelayStatus` refuses unknown
  fields, so update Politburo before relays that send it. Rust callers constructing `RelayStatus` supply the field.

## 1.3.0 (2026-12-21)

- Enable the BLE managed settings flag (4) and feature (128), with wire vectors. Relays must gate the flag on
  the display capability because older displays refuse it. Rust callers constructing `SettingsOffer` supply
  its new `managed` field.

- Share the relay POSIX time-zone validator and refuse NUL bytes in managed Wi-Fi CA text. Invalid time zones and
  CA text that older protocol builds accepted are now refused during import and config validation.
- Validate the size of completed display settings on BLE, including inherited defaults. A sparse config whose
  completed record is too large is refused. Existing wire vectors retain their format.

- Allow single interior dots and underscores in relay hostnames and display names. Displays and relays built
  against the old rule refuse records that use these characters.
- Draft managed-mode contracts, additive only: `hopaganda_proto::managed` (feature `json`) types and validation for
  the device HTTPS bodies and the managed MQTT payloads, `DeviceId` as a JSON string, `state::next_revision` and
  `state::stream`. Managed relays take their hostname, NTP server, OLED timeout, relay image and display firmware
  package from Politburo, fetched over device HTTPS. `managed::Availability` encodes the bare `online`/`offline`
  availability payload; the MQTT guide gives its bytes, the Last Will and how to read retained availability.
  New guide [device HTTPS interface](docs/device-api.md); managed sections of the MQTT, link and enrollment guides.

## 1.2.0 (2026-12-19)

- Display settings from the relay: `hopaganda_proto::settings` with the settings record (tag, length, value; unknown
  tags skipped), limits, firmware defaults and, with the new `hash` feature, the record fingerprint and PBKDF2-HMAC-SHA256
  token hashes. Link feature 64, request `Settings` (6) and response `Settings` (8); `Hello` and `Welcome` can end with
  the settings state and offer. Without them every message is byte for byte as before. New `Error::InvalidSetting`.
- `FIRMWARE_RESUME_S` (60) and `FIRMWARE_TURN_S` (90): how long a display keeps resuming a firmware transfer without
  a new chunk, and how long a relay holds its turn after the last one. The link guide describes the turn and resume.
- The byte after the settings fingerprint in `Welcome` is a set of one-time requests: 1 drop local values, 2 enter
  maintenance. Other bits are refused.
- `Hello` can end with the display's IPv4 address while it serves its maintenance page on station Wi-Fi; `settings`
  is then written even when absent.
- Full backups and replacement: a replacement relay takes over the backed-up identity, associations and bonds
  (`docs/security.md`).

- `Hello` is reordered into identity (ID, model, firmware, build), panel, features, start reason, power (battery
  millivolts and a new power state: on battery, charging, charged, external without charging), relay signal and
  frames. Every field is required. Incompatible with displays and relays before this change.
- `Welcome` can end with the relay's UTC offset in minutes, for displays that announce the new feature bit 32, local
  time. Without it every message is byte for byte as before.

## 1.0.0 (2026-12-19)

The first release of the standalone system: relay, displays and no central service. Developed as 0.2.0.

- Milestones record the 1.0.0 hardware status. `development/display-ota.md` describes display firmware updates
  through the relay over BLE.
- Link display firmware: requests `Firmware` (4) and `FirmwareFetch` (5), response `Firmware` (6) with version,
  package length and digest; start reason 5, maintenance. Hand-derived vectors.
- Build identity: link `Hello` ends with the running image's ELF SHA-256 (optional, 32 bytes; a `Hello` without it
  still decodes), and response `Firmware with build` (7) adds the package's build and a development force flag. The
  relay sends tag 6, unchanged, to displays that report no build. `firmware::app_build` reads the ELF SHA-256 from an
  image; `hopg-cli pack-firmware` prints it. Hand-derived vectors.
- Wifi template revision 2: optional heading, label and scan instruction colours (`Ink`: black, red, yellow, blue,
  green) and heading alignment (`Align`: left, center, right), on the wire after `show_logo` and in JSON as
  `heading_color`, `label_color`, `scan_color`, `heading_align`. A Wifi without them stays revision 1, byte for byte.
  Hand-derived vectors.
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
