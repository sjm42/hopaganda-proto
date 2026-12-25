# MQTT mapping

**Draft topic contract.** Use MQTT 3.1.1 over TCP with verified TLS 1.3 for managed connections. Standalone MQTT
is optional. Permit plaintext only for explicit standalone development. No broker-specific feature belongs in device firmware.

A relay has one client ID derived from its full factory ID. Bind that ID to its account. Use configurable root `hopaganda/v1` and twelve lowercase hex digits for `R` (relay) or `D` (display). Standalone authors can use browser, REST or MQTT. Managed integrations only use Politburo's API.

## Implemented subset

The standalone relay subscribes to its own `relay/R/set`, `relay/R/set/json` and `relay/R/set/text`. It publishes
relay availability, status, telemetry and default acceptance. BLE display state is visible in the relay UI/API.
The display MQTT routes, managed authority and provisioning below are planned. The first managed release reuses
the relay default route and the one-frame BLE delivery path.
[Managed pilot plan](https://github.com/sjm42/hopaganda-politburo/blob/master/docs/implementation-plan.md)

## Managed pilot

**Draft contract.** One shared broker, the root `hopaganda/v1`, an enrolled account per relay and the
direction-specific permissions below. Each payload has one wire format:

| Format | Where | Codec |
|---|---|---|
| v1 Postcard | `relay/R/set` content, `relay/R/reported` acceptance | `hopaganda_proto` records, [wire specification](protocol.md) |
| JSON record | `config`, `displays`, `command`, `config/reported`, `command/reported`, `status`, `display/D/status` | `hopaganda_proto::managed` (feature `json`) |
| Bare ASCII | `relay/R/availability` | `managed::Availability` |

The JSON rules apply to JSON records only: at most 16 KiB, unknown and duplicate fields refused, `"v":1` and the
relay ID in every record. Device HTTPS JSON bodies follow the same size and field rules without `v`; backup uploads
are opaque archive bytes and firmware downloads keep the files' own formats.

Physical BLE pairing and central approval decide which signs receive managed content. [Device HTTPS](device-api.md)
handles enrollment, pending display pairings, the revision check and backup uploads; backups stay off MQTT. Per-display
content routes in the general table are later work.

| Topic | Publisher | Payload | QoS | Retain |
|---|---|---|---:|---|
| `relay/R/set` | Politburo | v1 Content, relay target, central revision | 1 | Yes |
| `relay/R/config` | Politburo | `RelayConfig`: relay settings and display defaults | 1 | Yes |
| `relay/R/displays` | Politburo | `RelayDisplays`: the complete approved display list with names | 1 | Yes |
| `relay/R/command` | Politburo | `RelayCommand`: a one-time operation, such as opening a pairing window | 1 | No |
| `relay/R/reported` | Relay R | v1 Report acknowledging the durable central default | 1 | Yes |
| `relay/R/config/reported` | Relay R | `ConfigReported`: accepted and refused settings and display revisions, Wi-Fi source | 1 | Yes |
| `relay/R/command/reported` | Relay R | `CommandReport`: progress of one command | 1 | No |
| `relay/R/status` | Relay R | `RelayStatus`: mode, versions, uptime, Wi-Fi address, served content revision, firmware package, memory | 1 | Yes |
| `relay/R/availability` | Relay R and its Last Will | `Availability`: `online` or `offline` | 1 | Yes |
| `relay/R/display/D/status` | Relay R | `DisplayStatus`: last check-in, settings fingerprints and mask, central content | 1 | Yes |

The broker grants relay R subscribe on its `set`, `config`, `displays` and `command` topics and publish on its
`reported`, `config/reported`, `command/reported`, `status`, `availability` and `display/+/status` topics, nothing
else. Its client ID and username
are its ID. Credentials, including Wi-Fi passwords and admin token hashes, may travel on this per-relay,
TLS-protected and ACL-scoped connection.

### Remote relays

A relay reached over LoRa has the same topics and records under its own ID, but no broker session. Its bridge, the
enrolled relay it is paired with, subscribes to its `set`, `config`, `displays` and `command` topics, hands the payloads
on unchanged, and publishes what it reports. The broker grants a bridge the topics of the relays Politburo lists as
[enrolled through it](device-api.md#remote-relays), checked at each operation. Three things differ:

- `config` has `"wifi_local":true` and no Wi-Fi profiles. The relay keeps its own, and gives its displays those.
- `config` has `downloads`: a `token` that opens the relay's [firmware files](device-api.md#firmware-packages) and
  nothing else, and `wifi`, the *Service Wi-Fi*, if one is set. LoRa is too slow for firmware. While the relay has a
  file to fetch and no Wi-Fi, it looks for that network, which somebody brings along for a visit, and reports the file
  as `waiting`. Displays get the network after the relay's own profiles, if there is room.
- `status` has `link`: the bridge, the signal it receives, the signal the relay itself receives from it, if known, and
  how often it asks. Reports are that old at times, so the bridge also publishes when the relay asked to be heard. The
  bridge publishes `availability` on the relay's behalf: `offline` after three exchanges without an answer. When the
  bridge itself is lost, only its own Will is published, so its remote relays count as offline with it.

```json
{"wifi":[],"wifi_local":true,"downloads":{"token":"X2ZtdHuCiZCXnqWss7rByM_W3eTr8vkABw4VHCMqMTg","wifi":{"ssid":"Field phone","password":"correct-horse-42"}}}
```

```json
{"link":{"bridge":"0a1b2c3d4e5f","rssi_dbm":-97,"snr_quarters":10,"remote_rssi_dbm":-101,"remote_snr_quarters":4,"interval_s":300}}
```

### Revisions and acceptance

Content, settings and the display list are independent revision streams. Politburo issues each revision as
`max(now in Unix ms, last issued + 1)` (`state::next_revision`) and keeps the exact payload bytes per revision, so a
retry is identical. The relay checks the target relay ID and version, then decides with `state::stream`: a higher
revision replaces, a lower one is a stale retained copy and is ignored, the same revision with identical bytes is a
no-op and with other bytes a conflict. It reports the outcome in `config/reported`: the last durably accepted
revision per stream and the latest refused revision with its reason (`invalid`, `revision_conflict`,
`wrong_target` or `storage`). During an outage the relay serves its last accepted content and settings. After a
database restore, time-based revisions normally stay above what relays accepted; the [revision
check](device-api.md#revision-check) fences a relay that is ahead.

### Relay settings and display records

Relay hostnames and approved display names share the [settings hostname rule](link.md#settings-record).
Empty names use the device default. A dot makes the name a domain name. Underscores are outside DNS hostname
syntax and some DHCP servers ignore names containing them. Roll out compatible relay and display firmware
before assigning names with dots or underscores.

`relay_settings` holds what Politburo owns on the relay: the time zone (POSIX TZ, empty for UTC), hostname and NTP
server (empty for the relay's defaults), OLED timeout, heartbeat and telemetry intervals, one to three infrastructure
Wi-Fi profiles (none with `wifi_local`, for a [remote relay](#remote-relays)), the relay admin token hash, the display
firmware package to offer and the relay image to run. The first network join, the device URL and diagnostics stay
local. Time zones use the shared POSIX grammar, including the relay's daylight-saving rules. A zoneinfo name such as
`Europe/Helsinki` is refused on the wire: the relay's web page and Politburo translate names from the shared
`settings::ZONES` table, generated from tzdata, to their rules before saving. Empty selects UTC. Wi-Fi CA text cannot
contain NUL bytes.

Politburo's Wi-Fi changes are staged: the relay keeps its last working set, reverts when the broker cannot be reached
with the new one within 10 minutes, and reports `"wifi":"reverted"`. A local override, made on the relay's page or
through the recovery AP, is on the same trial. It reports `"wifi":"override"` until the despot adopts or replaces it with
a new settings revision, or what the relay reported before if it was undone.

`display_firmware` and `relay_firmware` name files by SHA-256 and size. Politburo serves them over device HTTPS at
[`GET /device/v1/firmware/{sha256}`](device-api.md#firmware-packages). The relay checks size and digest. It offers
the display package over BLE to displays of the package's model that run an older version, where a package for the
E1002 also fits an E1001; without
`display_firmware` it offers none and drops any package it holds. It installs the relay image when its digest
differs from the last one it installed this way; without `relay_firmware` it keeps its current firmware. Politburo
publishes a new config revision to roll out either. The relay reports both in `relay/R/status`; each display's
progress shows as its firmware version in `relay/R/display/D/status`.

`display_defaults` is a display settings record without `profiles` or `hostname`. The record a display should hold
is the defaults plus the relay's WPA-Personal profiles, in order, and its approved name as hostname
(`RelayConfig::display_record`). Enterprise profiles are left out because displays support WPA-Personal only. Every
such record must fit the BLE link after filling absent fields with display defaults. `DisplaySettings::encode_completed`
checks the exact completed record, and config validation checks it with a maximum-length name.
[BLE settings](link.md#display-settings)

Each approved display in `relay/R/displays` carries the `bond` mark from its pairing request, when present. A relay
grants content and settings only to the matching ID and bond. Records and already bound displays from before this
field use no mark. Upgrade Politburo first, then bridges, then their remote relays, before pairing displays with the
updated firmware. An older reader rejects a record containing the new field.

### Availability

`relay/R/availability` is the bare ASCII `online` or `offline`, with no quotes, whitespace or terminator.
`managed::Availability` encodes and decodes it; anything else is invalid and ignored.

| State | Bytes (hex) |
|---|---|
| `online` | `6f6e6c696e65` |
| `offline` | `6f66666c696e65` |

The relay:

1. sets a Last Will of `offline`, QoS 1, retained, before connecting, with a 60 s keepalive in managed mode, so the
   broker publishes the Will at most about 90 s after the connection silently fails;
2. after CONNACK and its subscriptions, publishes `online`, QoS 1, retained, then republishes its status records;
3. before a deliberate disconnect (restart, firmware install, decommissioning) publishes `offline`, QoS 1, retained,
   and waits briefly for its PUBACK. A clean DISCONNECT suppresses the Will, so this publish is what reports it.

Politburo reads availability as advisory presence:

- A message delivered with the retain flag, at subscribe or after a reconnect, is prior evidence: the last
  transition the broker saw, with no time. Show it as such; do not take its arrival as the transition time.
- A live message, without the retain flag, is a transition observed now; record its receipt time.
- No retained availability, for example after a broker restart, means unknown until the relay reconnects.
- `online` proves only a broker session. Delivery and display evidence come from the reports and status records,
  and a revoked or fenced relay stays so whatever its availability says.

### Commands

`relay/R/command` carries one-time operations, never retained, so a relay that is offline never receives a stale
one. Politburo sends a command only to a relay that is online and lists the matching feature in its status. Each
command has a request number unique for that relay and an expiry at most five minutes after issue. The relay drops a
command for another relay or one it has already seen, since QoS 1 may deliver twice. It refuses one that has expired
or arrives while its clock is unset, and reports the refusal.

`pair` carries the six-digit passkey a display shows and opens the relay's ordinary pairing window with it: one
display, five minutes, closed after three failed pairings. A display that enrolls in the window is submitted to
`POST /device/v1/displays/pending` with the command's `request`, and Politburo approves a submission that names its
own open request. The passkey is never stored, logged or retained by either side, and `Debug` output hides it.
`cancel_pair` closes the window its request opened. A window opened on the relay itself is not touched.

`relay/R/command/reported` follows the window: `opened`, `failed` with the count so far, `enrolled` with the
display, `closed` after the last failure, `expired`, `cancelled`, or `refused` with `expired`, `no_clock`, `full`,
`locked` or `busy`. These reports are progress for the operator; approval rests on the device HTTPS submission.

### Status

`relay/R/status` and `relay/R/display/D/status` are prior evidence. Each carries the time it was observed, absent
while the relay's clock is unknown. On every connect, after subscribing and publishing `online`, the relay
republishes all of its retained status records, because the broker keeps retained messages in RAM only. An
unchanged republish is the same evidence and does not move a sign's last-seen time.

A display's `settings` holds the fingerprint the relay offers, the fingerprint the display reported holding, its
local-field mask and whether it announced the managed capability. Adoption is confirmed when the display is
managed, its mask is 0 and the two fingerprints match. `content.stored` and `content.applied` are central
revisions, set only when the display's BLE frame revision and fingerprint match a frame the relay offered for that
central revision. Verify relay ID, display ID and revision when ingesting, and keep the last confirmed application
when newer acceptance or storage reports arrive.

### Vectors

`relay/R/config`:

```json
{"v":1,"relay":"0a1b2c3d4e5f","revision":1797724800000,"issued_ms":1797724800000,"relay_settings":{"time_zone":"EET-2EEST,M3.5.0/3,M10.5.0/4","hostname":"relay-lobby","ntp":"ntp.example.net","oled_timeout_s":120,"heartbeat_s":60,"telemetry_s":300,"wifi":[{"ssid":"Example-Infra","password":"correct-horse-42"},{"ssid":"Example-Corp","password":"enterprise-pass","username":"relay-0a1b","identity":"anonymous","server_domain":"radius.example.net","ca":"-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----\n"}],"display_firmware":{"sha256":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08","bytes":1835008},"relay_firmware":{"sha256":"60303ae22b998861bce3b28f33eec1be758a213c86c93c076dbe9f558c11c752","bytes":3190880}},"display_defaults":{"power_mode":"auto","checkin_battery_s":3600,"checkin_usb_s":300,"checkin_jitter_s":120}}
```

`relay/R/displays`:

```json
{"v":1,"relay":"0a1b2c3d4e5f","revision":1797724860000,"issued_ms":1797724860000,"displays":[{"display":"1a2b3c4d5e6f","name":"lobby"},{"display":"1a2b3c4d5e70","name":""}]}
```

`relay/R/config/reported`:

```json
{"v":1,"relay":"0a1b2c3d4e5f","observed_ms":1797724805000,"settings":{"revision":1797724800000},"displays":{"revision":null,"refused":{"revision":1797724860000,"reason":"invalid"}},"wifi":"central","ssid":"Example-Infra"}
```

`relay/R/status`:

```json
{"v":1,"relay":"0a1b2c3d4e5f","observed_ms":1797724805000,"mode":"managed","model":"Wio-LR2021","firmware":"1.3.0","uptime_s":86400,"rssi_dbm":-61,"address":"192.0.2.10","content_revision":1797724700000,"displays":2,"display_firmware":{"sha256":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08","state":"ready"},"relay_firmware":{"sha256":"60303ae22b998861bce3b28f33eec1be758a213c86c93c076dbe9f558c11c752","state":"running"},"heap_free":61234,"heap_min":48100,"psram_free":7340032,"features":["remote-pairing"]}
```

`relay/R/command` opening a pairing window, then cancelling it:

```json
{"v":1,"relay":"0a1b2c3d4e5f","request":17,"issued_ms":1797724900000,"expires_ms":1797724960000,"op":{"pair":{"code":"482915"}}}
```

```json
{"v":1,"relay":"0a1b2c3d4e5f","request":17,"issued_ms":1797724920000,"expires_ms":1797724980000,"op":"cancel_pair"}
```

`relay/R/command/reported`, an enrollment after one failed pairing and a refusal:

```json
{"v":1,"relay":"0a1b2c3d4e5f","request":17,"observed_ms":1797724930000,"state":"enrolled","failures":1,"display":"1a2b3c4d5e70"}
```

```json
{"v":1,"relay":"0a1b2c3d4e5f","request":17,"observed_ms":1797724901000,"state":"refused","reason":"busy"}
```

`address` is the relay's IPv4 address on its own Wi-Fi network, for an operator who can reach that network. It is
omitted without a lease. Politburo may see a different source address through NAT. `features` lists optional
managed features; `remote-pairing` means the relay takes `pair` commands.

`relay/R/display/D/status`:

```json
{"v":1,"relay":"0a1b2c3d4e5f","display":"1a2b3c4d5e6f","observed_ms":1797724810000,"model":"E1002","firmware":"1.2.0","power":"battery","battery_mv":3987,"battery_since_ms":1796063820000,"full_ms":1796038800000,"rssi_dbm":-70,"settings":{"offered":"2c26b46b68ffc68ff99b453c1d30413413422d706483bfa0f98a5e886266e7ae","held":"2c26b46b68ffc68ff99b453c1d30413413422d706483bfa0f98a5e886266e7ae","local":0,"managed":true},"content":{"stored":1797724700000,"applied":1797724700000}}
```

`battery_since_ms` and `full_ms` say since when the display runs on battery, and when the battery was first full after
external power last came. They are left out when unknown, and `battery_since_ms` on external power. Politburo before 2.2
refuses a status with either field, so update it before relays and displays.

## Topics

All rows are relative to the root. Desired content and settings travel toward the assigned relay. Reports travel back to the authority. Enforce the assignment and matching payload target before accepting a message.

| Topic | Payload | QoS | Retain |
|---|---|---:|---|
| `relay/R/set` | Default content, Postcard | 1 | Yes |
| `display/D/set` | Individual content, Postcard | 1 | Yes |
| `relay/R/set/json`, `display/D/set/json` | Standalone JSON content, any template with its `values` | 1 | Optional |
| `relay/R/set/text`, `display/D/set/text` | Standalone plain UTF-8 with markup | 1 | Optional |
| `relay/R/availability` | `online` or `offline` | 1 | Yes |
| `relay/R/status` | Latest heartbeat and capabilities as supported | 1 | Yes |
| `relay/R/telemetry` | Periodic measurements | 0 | No |
| `relay/R/reported` | Default acceptance | 1 | Yes |
| `display/D/reported` | Last applied report | 1 | Yes |
| `display/D/progress` | Accepted, transferred or failed report | 1 | No |
| `display/D/telemetry` | Check-in and refresh telemetry | 0 | No |
| `relay/R/config`, `display/D/config` | Versioned settings. The pilot uses the relay route. | 1 | Yes |
| `relay/R/command` | Authorized one-time management: `RelayCommand` in the managed pilot | 1 | No |

Use JSON for standalone status and telemetry. For standalone `reported` and `progress` use the binary Postcard
Report with the relay-assigned revision. For example, publisher revision 100 accepted as local revision 7 is
reported as 7. A no-op keeps 7. An unassigned rejection is a local diagnostic. Never echo submitted content,
source fingerprints or credentials in reports or public status.

Use v1 Postcard records for managed content and acceptance reports over verified TLS in the direct Wi-Fi pilot.
Any future application protection profile is a separate contract. Broker-generated availability is advisory.
When per-display assignment is introduced, Politburo can materialize effective per-display directives. The broker
grants each relay or designated bridge only its necessary topics.

## Standalone acceptance

For example, `hopaganda/v1/relay/001122334455/set/text` can receive `# Welcome` followed by a newline and a visitor message. The JSON suffix takes the REST content body. The unsuffixed topic takes [Postcard](protocol.md). All three enter the same content manager.

1. Bound, authenticate as applicable, validate, and normalize the input. Reject mismatched targets. Unknown display IDs do not implicitly enroll. Keep one effective desired state per target.
2. Keep the last accepted source fingerprint **per exact topic** across reboot. The key includes the root, target and input format suffix. Compare exact original payload bytes (including any source revision), or a stable collision-resistant digest of those bytes. Treat persisted fingerprints as private input state. Do not use the normalized local directive as the fingerprint. For a retained delivery matching that fingerprint, ignore the replay, even after a later REST edit. Use stable publication revisions where available. Do not compare independent publisher revisions with local revisions.
3. Process fresh live publications in arrival order, including a deliberate repeat after an intervening edit. Identical current logical content costs no new content revision. Update changed input bookkeeping as needed. Commit source state and desired state consistently before reporting success.
4. Distinct unseen retained inputs after an outage are resolved in arrival order. Cross-topic publication chronology cannot be recovered. A publisher that needs ordering should use one authoritative topic. A zero-byte retained publish removes a broker record. It never means blank or remove override.

Example test: retain A, accept B through REST, reboot and redeliver A. B survives. A new live A can intentionally replace B. Replay each topic independently. Repeated QoS 1 messages must not trigger extra physical refreshes.

These rules follow the [MQTT 3.1.1 RETAIN and delivery semantics, sections 3.3 and 4.3](https://docs.oasis-open.org/mqtt/mqtt/v3.1.1/os/mqtt-v3.1.1-os.html). A broker acknowledgement alone does not establish durable application acceptance or physical refresh.

## Connection lifecycle

Use a clean MQTT 3.1.1 session. Set a retained QoS 1 Last Will of `offline` before connecting. Publish `online` after connection and subscriptions, and `offline` before graceful disconnect. Resubscribe and reconcile state after reconnect. Retry inside the MQTT service indefinitely with jittered exponential backoff from roughly 1 to 60 seconds. Keep the local UI and cached content working. A broker outage is never a reset condition.

Defaults are heartbeat every 60 s, full telemetry every 300 s, display telemetry at check-in, immediate state transitions and rate-limited errors. Report settings, limits, battery, last applied revision and refresh reason only as applicable. A new acceptance does not erase the last applied report.

Politburo stores desired state even while disconnected, collapses pending updates and republishes current defaults on broker recovery. Keep per-topic publication ordering and acknowledge the exact pending generation. Clear obsolete retained records on removal. A retained report is prior evidence and cannot establish fresh presence. Verify with a broker restart, lost final publish, duplicate delivery, conflicting writers and an offline subscriber.
