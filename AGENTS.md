# Contributor instructions for the portable protocol and CLI

This repository holds the protocol library and `hopg-cli`, released as 1.0.0, and the shared design documents. Read the current [milestone](development/milestones.md) before implementation. Follow the [shared workflow](development/collaboration.md) and [review checklist](development/review.md). Offline, find the shared guides under the sibling `hopaganda-proto/development/` directory.

## Firmware requirements

- Write the entire Hopaganda firmware application in Rust, including startup, board drivers and hardware adapters.
  Do not write, generate or add C or C++ source, headers, shims or custom native ESP-IDF components.
- Define a Rust `fn main()` for each firmware binary and build it with Cargo. For ESP-IDF builds, use `esp-idf-sys` with
  `binstart` and use `embuild` in `build.rs` to propagate the SDK configuration and linker arguments. Use the standard
  SDK and bootloader through this build flow.
- Prefer the high-level `esp-idf-svc` and HAL APIs. Use Rust SDK bindings when those APIs lack an operation. Keep
  ESP-IDF dependencies in the firmware crates.

## Ownership and checks

Own shared state semantics, Postcard layout, exact fixtures and transport mappings. Read [architecture](docs/architecture.md), [wire specification](docs/protocol.md) and [MQTT](docs/mqtt.md) first. Coordinate interface changes with all consumers. Never reuse wire indices. Distinguish draft assignments from verified bytes.

First build the `hopaganda-proto` library for `no_std` + `alloc` with optional JSON. Keep ESP-IDF, MQTT clients and CLI dependencies out of the core. Plan a same-repo `hopg-cli` workspace member for encoding, decoding, size, publishing and monitoring. Introduce a separate `hopaganda-crypto` crate only when evaluation begins. No cyclic renderer dependency.

Use stable Rust on Linux. Once manifests exist run `cargo test --workspace`, `cargo check -p hopaganda-proto --no-default-features` and round-trip the published hex vectors independently. Cover malformed inputs, UTF-8 byte lengths, target mismatch, retained replay and bounded decoding.

## Working agreements

- One writer per repository. Inspect status and preserve unrelated edits. Use adjacent checkouts for local path dependencies. Bring cross-component changes to the protocol owner with a reproducer and compatibility impact.
- English, Rust 2024, snake_case modules, CamelCase types, 120-column formatting and consistent imports. Use `cargo fmt --check` and Clippy when a manifest exists. Avoid panic, expect and unwrap in operational paths. Favor focused local tests and justified dependencies. No CI or container requirement.
- Retain the MIT license for project work and preserve third-party notices. Use SPDX identifiers where appropriate. Keep private branding, infrastructure secrets, real backups and installation data out of Git. Public fixtures are fictional.
- Verify changes and inspect the staged diff before any local commit. No remote pushes, tags or history rewrites without explicit direction. Report the exact checks, commits, dependency revisions and remaining hardware gaps. Update relevant documentation when behaviour changes.
