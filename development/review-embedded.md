# Embedded review supplement

Apply [general review](review.md). Name the hardware revision, target, toolchain and exact dependency commits. No device operations during a read-only review.

- Walk reset, deep-sleep wake, interrupted reset and failed peripheral startup. Check actual pins, shared buses, strap levels, power rails and safe disabled peripherals against the board reference.
- Check stack usage, internal heap versus PSRAM, bounded queues and allocations before decoding. Trace long CPU work and locks across await points. Check watchdog progress during flash operations.
- Disconnect Wi-Fi, time and MQTT in turn on paper. Distinguish a recoverable service failure from an unexpected top-level return. Check DNS and both address families.
- Walk power loss at each durable commit, migration, key reservation, restore and OTA transition. Check rollback can read its prior state.
- Trace a missing frame, interrupted BLE transfer, slow panel and delayed completion report. Check capacity against actual bond and persistent-storage limits.
- Request only relevant measurements. Record board, release profile, revision, test conditions, observed values and uncertainty. A linked image alone cannot establish electrical behaviour.
