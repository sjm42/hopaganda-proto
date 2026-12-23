# LoRa transport budget

**Built, in a different form.** Relays have an [experimental link](https://github.com/sjm42/hopaganda-relay/blob/master/notes/hardware.md#remote-relays-over-lora), off by default, that makes a relay without a network a [remote relay](enrollment.md#remote-relays-over-lora) of an enrolled one: larger records go in pieces with repeats, and settings and display approvals travel too. What follows is the earlier design. Provision both powered gateways over Wi-Fi. Begin with a private single hop. The bridge subscribes on behalf of remote displays. It unwraps MQTT, carries the application data across the radio and returns status. The remote relay renders locally. No MQTT over LoRa, MeshCore dependency or mesh routing requirement.

## Hard limit versus design target

The [Semtech LR2021 data sheet, rev. 1.1, p. 58, LORA_PL_LR1 and LR2](https://www.mouser.com/pdfDocs/61979758LR2021_V1_1_datasheet.pdf#page=58) specifies these **sub-GHz LoRa payload** ranges.

| Mode | Bytes per payload | Space remaining after 128 application bytes |
|---|---:|---:|
| Ordinary combinations of bandwidth, spreading factor and coding rate | 1–255 | 127 |
| Long interleaving with CRC enabled | 1–253 | 125 |

Count every byte placed in the radio payload. Subtract routing, transport identifiers, security metadata, tag and any fragment header from the mode limit. For example, a 128-byte directive plus 16 bytes of custom headers and a 16-byte tag uses 160 bytes, leaving 93 in the more restrictive mode. This is illustrative arithmetic, not an assigned header. Physical-layer preamble, header and radio CRC also affect airtime. The earlier 184-byte MeshCore budget does not govern this link.

Prefer one authenticated packet for routine directives. Use template IDs and compact values when possible. A Wi-Fi-sized directive can exceed radio capacity. Report that explicitly until a bounded fragmentation protocol exists. Never truncate credentials or send bitmaps over this path. Keep large enrollment exchanges on Wi-Fi. Decide how to rekey remote devices before enabling them.

## Reliability experiment

For fixed radio settings, longer messages generally occupy the channel longer. Interference, fading and coding determine whether that increases loss modestly or sharply. A maximum length cannot predict delivery probability.

Use the same nodes, placement, antenna arrangement, frequency, power, bandwidth, spreading factor, coding and interleaving across a sweep. Compare total payloads of 32, 64, 128, 160, 192 and the selected maximum. Record sample count, airtime, successful unique deliveries, retries, latency, RSSI and SNR for both a clear and a representative noisy site. Respect applicable local airtime and power limits. Compare delivered bytes per second including acknowledgements and retries. Repeat before choosing a cutoff.

Plan bounded retries, duplicate suppression, a way to request latest state after loss, and superseding obsolete queued work. Keep security between authority and remote relay where feasible. Radio addressing, acknowledgement format and retry intervals remain open.
