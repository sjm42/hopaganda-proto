# Hopaganda protocol

Hopaganda distributes short announcements and guest Wi-Fi information to signs. Enter the network name and password once. A relay renders the instructions and QR code locally, and each sign picks up the latest image when it wakes.

**Design stage.** This repository holds the cross-component specifications. No crate, CLI or protocol version has shipped. The first implementation target is a portable Rust library plus `hopg-cli`. The first physical demonstration uses the relay's OLED for text.

## Find the right document

| Question | Start here |
|---|---|
| What can run without a server? | [Architecture and decisions](docs/architecture.md) |
| What does a directive mean, and what bytes cross the wire? | [Postcard contract and examples](docs/protocol.md) |
| How do REST, MQTT and retained messages interact? | [MQTT mapping](docs/mqtt.md) and [relay REST API](https://github.com/sjm42/hopaganda-relay/blob/master/docs/api.md) |
| Who can join, configure or revoke a device? | [Enrollment and ownership](docs/enrollment.md) |
| Where do keys live, and how does restore work? | [Security and full backups](docs/security.md) |
| How does a sign check in and receive pixels? | [Rendering and BLE delivery contract](docs/rendering.md) |
| How small should a directive be? | [Radio budget and deferred transport](docs/lora.md) |
| What should we build first? | [Milestones and acceptance tests](development/milestones.md) |
| How do contributors coordinate and review? | [Collaboration and reusable prompts](development/collaboration.md) · [General review](development/review.md) |

## Repository map

Clone the repositories as siblings for local path dependencies. Each has its own Git history, releases and license file. A portable library consumer should only need `hopaganda-proto`.

| Repository | Responsibility |
|---|---|
| **hopaganda-proto** | Portable `no_std` + `alloc` data model, Postcard encoding, optional JSON, host CLI and shared contracts |
| [hopaganda-relay](https://github.com/sjm42/hopaganda-relay) | ESP32-S3 gateway, local editor, persistent state and frame production |
| [hopaganda-render](https://github.com/sjm42/hopaganda-render) | Shared typography, layout, QR codes and Linux previews |
| [hopaganda-display](https://github.com/sjm42/hopaganda-display) | Sleeping BLE client, physical panel and power management |
| [hopaganda-politburo](https://github.com/sjm42/hopaganda-politburo) | Optional central management, content API and distribution |

Start with [contributor instructions](AGENTS.md). Follow links between repositories on the matching branch or, offline, open the same path under the sibling checkout. [Changelog](CHANGELOG.md) · [MIT license](LICENSE).
