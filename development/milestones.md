# Development plan and acceptance

All implementation boxes start open. Release numbers below describe a proposed **relay** sequence. Repositories release independently. Hardware observations made with vendor firmware are not Hopaganda test results.

## Before implementation

- [ ] Independently review the cross-repository design, privacy boundaries and proposed byte assignments.
- [ ] Resolve conflicting interpretations in the authoritative document and record the commit before dependent work.
- [ ] Implement the portable protocol first. Verify exact byte vectors and malformed input on Linux. Keep CLI, optional JSON and later crypto out of the minimal dependency graph.

## Relay 0.1.0 · standalone Wi-Fi and diagnostics

Start with USB-powered Wio-LR2021 hardware. Once the protocol is stable, Linux renderer work may proceed independently. Rich rendering is not a gate for 0.1.0.

- [ ] Build locally for `xtensa-esp32s3-espidf`. Record toolchain, firmware size, 16 MiB flash and 8 MiB PSRAM detection. Flash over native USB with the operator.
- [ ] Verify PCA9535, OLED, button and LED. Exercise preview, timeout, identification and degraded operation with an unavailable OLED. No Media HAT, active LoRa or BLE.
- [ ] Test first-boot AP, three Wi-Fi profiles, Personal and Enterprise support, DHCP, fixed IPv4, automatic IPv6, manual NTP, recovery and confirmed reset. Test without Internet.
- [ ] Exercise mobile-friendly administration, optional local authentication, REST, editor, welcome/default content, event log, diagnostics and development full backup/restore including dummy private keys.
- [ ] Use `hopg-cli` on Linux to encode, decode, size, publish and observe reports. Verify Postcard, JSON and text standalone submissions, MQTT 3.1.1 TLS, availability and telemetry. Test without a broker too.
- [ ] Persist before success, detect no-ops, reconcile retained messages with local changes, restore after power failure and handle invalid input. Show plain text on the OLED without claiming delivery.
- [ ] Disconnect Wi-Fi, NTP and broker in turn. Verify recovery with no reboot loops. Test storage failure and rollback-safe migration.
- [ ] Test development OTA between two compatible builds, same-version reinstall, rejection of older ordinary updates and rollback after failed self-test. Record heap/stack, flash use and outstanding risks.

## Relay 0.2.0 · standalone external signs

- [ ] Linux previews and deterministic E1002 pixels, JetBrains Mono, markup, optional logo and QR codes. Decode fixtures independently, then scan real panels.
- [ ] Display wake/sleep experiment, BLE discovery and pairing, persistent association and full frame exchange. Verify offline recovery, deduplication, delayed reports and manual maintenance.
- [ ] Measure active time, sleep current when feasible, transfer time, refresh time, Wi-Fi coexistence and resource costs before claiming capacity. Test multiple signs. E1001 remains deferred.

## Relay 0.3.0 · managed installation

- [ ] Debian service, dedicated broker, authorization integration, scoped password updates, content sharing, preview, approval, status history and outage recovery.
- [ ] Evaluate pure Rust hybrid protection independently. Verify identity confirmation, rekey, counter persistence, revocation and database recovery before enabling any experimental security profile.

## Relay 0.4.0 · private radio extension

- [ ] Provision over Wi-Fi. Test one bridge and one remote relay. Measure payload and delivery constraints before choosing framing, retry and rekey policies.

No CI, Docker workflow or per-task paperwork required. Use [handover guidance](collaboration.md) and keep phase-specific measurements near the relevant component.
