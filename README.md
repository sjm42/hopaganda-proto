# Hopaganda protocol

<img src="images/hopaganda-logo.png" alt="Hopaganda logo" width="420">

Hopaganda distributes short announcements and guest Wi-Fi information to signs. This repository holds what its parts
agree on: the message formats, the shared design documents and a command-line tool. Start with the [project
introduction](https://github.com/sjm42/hopaganda).

## Features

- **Documented protocol** with [test vectors](docs/protocol.md), as a portable `no_std` Rust library.
- **Content records** of five templates in at most 4 KiB, as compact Postcard or as JSON.
- **BLE link** between display and relay: pairing by code, check-in, pictures, settings, firmware and power state.
- **Managed protocol** between relay and Politburo over MQTT and HTTPS: enrollment, content, settings, display
  approvals, firmware, backups and reports, also for remote relays over LoRa.
- **Shared rules** for settings, host names and time zones, so every part accepts and refuses the same values.
- **Firmware packages** for displays, compressed in blocks and checked by SHA-256.
- **[`hopg-cli`](hopg-cli/README.md)** encodes and publishes content, packs display firmware and moves relay storage.
- **Versions work together.** The link and the managed protocol are still version 1. Update Politburo first, then
  relays, then displays.

The library uses `no_std` with `alloc` and has no default dependencies. The separate Linux client is
[hopg-cli](hopg-cli/README.md).

## Using the library

Add `hopaganda-proto = { path = "../hopaganda-proto" }` under `[dependencies]` in a sibling checkout.
Use `encode`, `encoded_len` and `decode` for one complete Postcard application record. The codec
implements the specified subset directly. It borrows plain text on decode and checks the 4,096-byte
record cap before allocating on encode. Use `decode_content` to check a route's expected target.
The `json` feature adds `json::encode` and `json::decode` for full content records.

The `state` module compares validated submissions. The caller authenticates and authorizes the sender,
looks up the last fingerprint per exact topic, assigns standalone revisions and persists changes before
acknowledging them. Keep payloads and fingerprints out of public diagnostics.

## Local verification

Run on stable Rust from this directory. The tests read the published fixtures from the wire specification.

```sh
cargo test --workspace
cargo test --workspace --all-features
cargo check -p hopaganda-proto --no-default-features
cargo tree --no-default-features
cargo fmt --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

With a bare-metal target installed, also run
`cargo check --target thumbv7em-none-eabihf --no-default-features`.
This library has no flashable image.

## Find the right document

| Question | Start here |
|---|---|
| What can run without a server? | [Architecture and decisions](docs/architecture.md) |
| What does a directive mean, and what bytes cross the wire? | [Postcard contract and examples](docs/protocol.md) |
| How do REST, MQTT and retained messages interact? | [MQTT mapping](docs/mqtt.md) and [relay REST API](https://github.com/sjm42/hopaganda-relay/blob/master/docs/api.md) |
| Who can join, configure or revoke a device? | [Enrollment and ownership](docs/enrollment.md) |
| How does a managed relay talk to Politburo over HTTPS? | [Device HTTPS interface](docs/device-api.md) |
| How do pairing, enrollment and updates run, step by step? | [Flows in diagrams](https://github.com/sjm42/hopaganda-politburo/blob/master/docs/flows.md) |
| Where do keys live, and how does restore work? | [Security and full backups](docs/security.md) |
| How does a sign check in and receive pixels? | [Rendering and BLE delivery contract](docs/rendering.md) |
| How does a display pair with its relay over BLE? | [BLE link: GATT, passkey binding and check-in](docs/link.md) |
| How do relays talk over LoRa? | [Remote relays](docs/enrollment.md#remote-relays-over-lora) · [Radio budget](docs/lora.md) |
| What should we build first? | [Milestones and acceptance tests](development/milestones.md) |
| How do contributors coordinate and review? | [Collaboration and reusable prompts](development/collaboration.md) · [General review](development/review.md) |

## Repository map

Clone the repositories as siblings for local path dependencies. Each has its own Git history, releases and license file.
A portable library consumer should only need `hopaganda-proto`.

| Repository | Responsibility |
|---|---|
| **hopaganda-proto** | Portable `no_std` + `alloc` data model, Postcard encoding, optional JSON, host CLI and shared contracts |
| [hopaganda-relay](https://github.com/sjm42/hopaganda-relay) | ESP32-S3 gateway, local editor, persistent state and frame production |
| [hopaganda-render](https://github.com/sjm42/hopaganda-render) | Shared typography, layout, QR codes and Linux previews |
| [hopaganda-display](https://github.com/sjm42/hopaganda-display) | Sleeping BLE client, physical panel and power management |
| [hopaganda-politburo](https://github.com/sjm42/hopaganda-politburo) | Optional central management, content API and distribution |

Start with [contributor instructions](AGENTS.md). Follow links between repositories on the matching branch or, offline,
open the same path under the sibling checkout. [Changelog](CHANGELOG.md) · [MIT license](LICENSE).
