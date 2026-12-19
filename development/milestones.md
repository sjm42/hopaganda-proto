# Development plan and acceptance

Release numbers below describe the relay sequence unless a component is named. The first standalone release was
1.0.0, developed as 0.2.0. Repositories release independently. The first managed release is unassigned.
Hardware observations made with vendor firmware are not Hopaganda test results.

The [firmware requirements](collaboration.md#firmware-requirements) apply to every firmware milestone.

## Before implementation

- [x] Independently review the cross-repository design, privacy boundaries and proposed byte assignments.
- [x] Resolve conflicting interpretations in the authoritative document and record the commit before dependent work.
- [x] Implement the portable protocol first. Verify exact byte vectors and malformed input on Linux. Keep CLI, optional JSON and later crypto out of the minimal dependency graph.

The [wire](../docs/protocol.md) and [MQTT](../docs/mqtt.md) checkpoint is
`8edf22255088087cee17b2dda7ab106e7ff4e1e02958f27fbef4da51aad75992`. The implementation pass compared
relay REST and persistence, renderer inputs, display acknowledgements and managed authority with the shared
specifications. Only the relay assigns standalone revisions. Public reports omit input data, and full backups
remain a separate privileged operation. A retained replay after a REST edit must preserve the edit. A failed
write must preserve both the previous state and its source bookkeeping.

The six hand-derived vectors matched an independent Python encoding and the Linux codec tests. The
[2026-12-16 design review](design-review-2026-12-16.md) records the findings at that checkpoint. See the later
milestones for implementation and verification evidence.

## Relay 0.1.0 · standalone Wi-Fi and diagnostics

Start with USB-powered Wio-LR2021 hardware. Once the protocol is stable, Linux renderer work may proceed independently. Rich rendering is not a gate for 0.1.0.

- [x] Build locally for `xtensa-esp32s3-espidf`. Record toolchain, firmware size, 16 MiB flash and 8 MiB PSRAM detection. Flash over native USB with the operator.
- [ ] Verify PCA9535, OLED, button and LED. Exercise timeout, identification and degraded operation with an unavailable OLED. No Media HAT, active LoRa or BLE.
- [ ] Test first-boot AP, three Wi-Fi profiles, Personal and Enterprise support, DHCP, fixed IPv4, automatic IPv6, manual NTP, recovery and confirmed reset. Test without Internet.
- [ ] Exercise mobile-friendly administration, optional local authentication, REST, editor, welcome/default content, event log, diagnostics and development full backup/restore including dummy private keys.
- [ ] Use `hopg-cli` on Linux to encode, decode, size, publish and observe reports. Verify Postcard, JSON and text standalone submissions, MQTT 3.1.1 TLS, availability and telemetry. Test without a broker too.
- [ ] Persist before success, detect no-ops, reconcile retained messages with local changes, restore after power failure and handle invalid input.
- [ ] Disconnect Wi-Fi, NTP and broker in turn. Verify recovery with no reboot loops. Test storage failure and rollback-safe migration.
- [ ] Test development OTA between two compatible builds, same-version reinstall, rejection of older ordinary updates and rollback after failed self-test. Record heap/stack, flash use and outstanding risks.

Status 2026-12-18: the relay runs daily on one board with station Wi-Fi, manual NTP, the web interface and OLED. OTA
over HTTP between two builds works. The remaining boxes need their listed checks; see the relay's
[hardware evidence](https://github.com/sjm42/hopaganda-relay/blob/master/docs/bring-up.md#hardware-evidence).

## Relay 1.0.0 · standalone external signs

Released 2026-12-19, with display, renderer and protocol 1.0.0. Developed as 0.2.0.

- [x] Linux previews and deterministic E1002 pixels, JetBrains Mono, markup, optional logo and QR codes. Decode fixtures independently, then scan real panels.
- [x] Display wake/sleep experiment, BLE discovery and pairing, persistent association and full frame exchange. Verify offline recovery, deduplication, delayed reports and manual maintenance.
- [x] Display firmware through the relay over BLE: `HGFW` packages, build identities and a development force. See
  the [analysis](display-ota.md).
- [x] Update a display over BLE on hardware: 1.33 MB in 213 s at close range, the new image confirmed at its first
  check-in.
- [ ] Measure the BLE firmware transfer rate at a sign's distance, and test rollback of a broken image on hardware.
- [ ] Measure active time, sleep current when feasible, transfer time, refresh time, Wi-Fi coexistence and resource costs before claiming capacity. Test multiple signs. E1001 remains deferred.

Status 2026-12-18, one relay and one E1002: all five templates, `[center]` and the relay's Preview drew as
previewed. A phone joined the guest network from the Wi-Fi QR code on the panel. Pairing, check-ins, delivery,
`Current` answers, removal, BLE time hand-over and signal reports work. With the relay off, the display kept its
picture, survived a power cycle and recovered at the first check-in after the relay returned. Display OTA over HTTP
works. Measured so far: a full refresh takes 33 s, a check-in visit 0.8 s, rendering on the relay about 0.9 s with
about 80 KiB of its 192 KiB stack. A 5,210-byte frame took 2.8 s over BLE. Open: sleep current, Wi-Fi coexistence
under load, a second display, and a longer range test.

## 2026-12-19 · standalone checkout after the dependency refresh

| Checkout | Manifest version |
|---|---:|
| Protocol library | 1.2.0 |
| Renderer | 1.2.0 |
| Relay | 1.2.2 |
| Display | 1.1.2 |
| hopg-cli | 1.0.0 |
| Politburo | Design only |

These are checkout versions after the operator's version bumps and Cargo updates. The relay and display
lockfiles resolve the sibling protocol and renderer to 1.2.0. The newest BLE greeting layout requires paired
relay and display builds. The settings exchange, token storage and relay replacement restore belong to this
standalone work. Their hardware verification is separate from the 1.0.0 bench results above.

Linux checks passed on the updated lockfiles with stable Rust. Protocol ran all workspace features (53 tests)
and built without default features. Renderer ran all features (44 tests including the doctest). Display passed
55 host tests. Relay passed 47 host tests with the built CLI and `--include-ignored`. No board or broker was
used for these checks. Release images: relay 3,167,392 bytes and display 2,188,752 bytes, each about a third to a
half of its 6 MiB slot.

This round added relay-distributed display settings with per-field inheritance, display names, full relay backups
with BLE bonds and identity takeover, maintenance on request with a link to the display's page, immediate
report-back check-ins, firmware transfers that resume after a dropped link or a busy relay, and a quieter display
console. On the bench, with two displays on one relay, a BLE firmware update finished while the other display
checked in and fetched content.

- [x] Hand relay settings to a display: inherited and local fields, **Use relay settings**, the name on its page.
- [x] Restore a full backup on a second relay board: identity takeover, bonds, display Wi-Fi. On 2026-12-20 a
  new board took over a working relay: its displays checked in without pairing, and DHCP gave it the old address
  because it took over the Wi-Fi MAC. A factory reset with the USER button, after its polarity fix, works on the
  replacement.
- [x] Request maintenance from the relay: green press shows the access screen, a timer wake keeps the content, the
  list links to the page and drops the link when the display leaves.
- [ ] Unbound display with Wi-Fi: stays in maintenance; below 3.5 V on battery sleeps with button-only wake.
  Staying in maintenance works (2026-12-20). The low-battery rule is untested.
- [ ] Time PBKDF2 token checks on the display and the cost of report-back visits. Not measured; token checks and
  report-back visits felt quick on the bench (2026-12-20).

## Next · managed installation

The first Politburo pilot uses one shared MQTT broker, an Internet-reachable HTTPS device endpoint and one central
content default and display policy per relay. The despot approves devices and manages all content and settings.
Managed relays continue serving cached policy through outages.
[Implementation plan](https://github.com/sjm42/hopaganda-politburo/blob/master/docs/implementation-plan.md)

- [ ] Prove the durable content and publication path on Linux with a simulated relay and disposable broker.
- [ ] Run both managed relay connections over ESP-IDF mbedTLS with TLS 1.3 and PSRAM buffers. Qualify the actual
  HTTPS and broker certificates, cold-boot NTP gating and a concurrent BLE firmware transfer on the ESP32-S3.
- [ ] Prove HTTPS enrollment, per-relay MQTT access and central approval of physically paired signs. Exercise
  outages and green-button check-in while authoring remains central.
- [ ] Distribute and enforce operational settings, Wi-Fi profiles and admin tokens on relays and their displays.
  Confirm the settings each device adopted, and use the last effective check-in policy for fleet status.
- [ ] Add the editor, preview and site-grouped status summary for content, firmware and missing devices. Deliver
  paste-ready commissioning instructions and an operating manual. Rehearse local relay restore and recovery from
  a daily Politburo database snapshot. Keep the current revocation journal on a database-only restore and
  rehearse the despot's review before reopening device access after a full VM rollback.
  Guest Wi-Fi rotates through ordinary overnight edits.
- [ ] Upload relay archives automatically over HTTPS. Make the default 30-day retention configurable. Keep
  archive retrieval separate from relay-local restore.
- [ ] Extend the pilot to per-sign blank retirement, firmware distribution and per-sign policy if needed.
- [ ] Evaluate pure Rust hybrid protection independently. Verify identity confirmation, rekey, counter persistence, revocation and database recovery before enabling any experimental security profile.

## Later · private radio extension

- [ ] Provision over Wi-Fi. Test one bridge and one remote relay. Measure payload and delivery constraints before choosing framing, retry and rekey policies.

No CI, Docker workflow or per-task paperwork required. Use [handover guidance](collaboration.md) and keep phase-specific measurements near the relevant component.
