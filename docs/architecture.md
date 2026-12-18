# System architecture

**Design baseline.** “Committed” describes intended behaviour. “Default” means configurable or subject to measurement. “Deferred” belongs to a later milestone. “Experimental” requires feasibility or security evaluation. None of these labels claims a working implementation. See [release scope](../development/milestones.md).

## Three installations, one relay firmware

```text
Standalone     browser / REST / optional MQTT → relay → BLE displays
Managed        integrations → Politburo → MQTT broker → Wi-Fi relays → BLE displays
Extended       broker → Wi-Fi bridge → private LoRa link → remote relay → BLE displays
```

Arrows show content flow. Relays open outbound connections. A display initiates its BLE connection. Status travels back up the same route. Management traffic runs on the infrastructure network. The guest SSID displayed to visitors is independent.

A standalone installation works with a relay, browser and displays. It requires no broker, public Internet, account or central service. First bring-up works without any external panels. The onboard OLED previews the latest accepted message and shows diagnostics. It has no display ID, enrollment or delivery acknowledgement.

Politburo is an optional Rust service on a Debian VM. Integrations use its REST API. Politburo owns managed content, configuration and MQTT publications. It can share the VM with a dedicated broker and local time service. A managed relay remains managed when disconnected. No inbound management connection from the VM, multicast discovery or relay-to-relay IP connectivity is required.

The future bridge subscribes on behalf of assigned remote relays and forwards protected application messages. Wi-Fi commissioning precedes remote installation. See [radio scope](lora.md).

## Why these boundaries exist

| Decision | Consequence |
|---|---|
| Full replacements with increasing revisions | Queues can discard superseded content. A lost final update still needs retained state, retry or explicit reconciliation. |
| Postcard inside transport-specific framing | All endpoints are Rust. Compact bytes can cross Wi-Fi and a future radio link without sending MQTT on the radio. |
| Relay renders from data | Fonts and static labels stay near the sign. Large frames only cross the final BLE link. |
| One renderer on Linux and ESP32 | Previews can predict clipping, colours and QR layout using the same assets and metrics. |
| Display initiates check-in | Battery devices choose when to sleep. An always-powered relay advertises. Immediate remote wake-up is unavailable. |
| Durable directives on relay, compressed pixels on display | A relay recovers offline, and a sign can perform a maintenance redraw while disconnected. No rendered framebuffer cache on the relay. |

## Model and identity

A **relay** is a powered gateway. A **display** is an external sign bound to one relay. Use the factory base MAC as a six-byte ID within the appropriate namespace. Do not depend on a changing BLE advertisement address. Identity, proof of possession and administrative approval are distinct. Human names and site membership live primarily in Politburo.

A **content object** is reusable authoring data. A **directive** is a complete replacement for one target, including its revision. A **template** selects a versioned layout. A **frame** is a canonical, panel-sized array of palette indices. Content revisions, template revisions, configuration revisions, cryptographic counters and the wire version have different lifetimes.

Design for up to 64 associated external displays per relay, typically around twelve. Verify capacity with measured RAM, bond storage and check-in load. This is neither a wire limit nor a simultaneous connection count.

## From password change to pixels

1. An operator edits one shared Wi-Fi object. Later a scoped integration can patch just the password. Merge and validate at the authority and compare the resulting logical content.
2. Persist an actual change and assign new revisions. Return success for accepted state without waiting for physical displays. An unchanged submission keeps the meaningful timestamp and revision.
3. In managed mode materialize per-display desired states, retain the default for future sign enrollment and publish the latest states. On broker recovery republish from the database, including clears.
4. The relay validates the message, persists it and reports acceptance. It can continue serving a previous valid assignment if the desired one cannot yet be rendered. Keep diagnostics for the discrepancy.
5. On check-in, compare the known output identity with the sign's valid frame. Render on demand when needed. A sign may acknowledge a newer revision with identical pixels without receiving another frame.
6. The sign stores and verifies its frame, disconnects, refreshes and reports completion on its next check-in. See [delivery contract](rendering.md).

When several updates arrive during a refresh, finish the active refresh and keep only the latest pending state. There is no expiry, playlist, forced priority update or scheduled password activation. Plan infrequent overnight rotations around check-in delays. Old guest access information may remain visible during outages.

## Ownership and precedence

| Responsibility | Standalone | Managed |
|---|---|---|
| Desired content and revision allocation | Relay, via REST/editor and optional MQTT | Politburo, via its API |
| Display association | Local approval | Physical pairing plus central approval |
| Orientation, timings and templates | Local administrator | Politburo |
| Wi-Fi, IP and DNS | Local | Local recovery |
| Time | Local configuration | Central default with local override |
| Broker access and key policy | Local, if enabled | Enrollment and authorized updates |
| Physical reset | Available | Available |

Resolve individual override → relay-wide default → configured welcome → built-in identification. Explicit blank suppresses inheritance. Removal restores inheritance. Neither operation forgets the display. [Enrollment](enrollment.md) covers changes of ownership.

## Out of scope

No cloud requirement, mDNS, Docker, CI setup, network-controller integration, uploaded graphics or fonts, general scripting, general mesh routing, OpenDisplay compatibility, meter software or Media HAT. No dependence on secure boot or flash encryption initially. BLE firmware transfer ([analysis](../development/display-ota.md)) and runtime templates have no release commitment. Keep future interfaces small until there is hardware evidence for more.
