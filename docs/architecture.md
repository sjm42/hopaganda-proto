# System architecture

**Design baseline.** “Committed” describes intended behaviour. “Default” means configurable or subject to measurement. “Deferred” belongs to a later milestone. “Experimental” requires feasibility or security evaluation. None of these labels claims a working implementation. See [release scope](../development/milestones.md).

## Three installations, one relay firmware

```text
Standalone     browser / REST / optional MQTT → relay → BLE displays
Managed data   integrations → Politburo ⇄ MQTT broker ⇄ Wi-Fi relays ⇄ BLE displays
Managed admin                 Politburo ⇄ device HTTPS ⇄ Wi-Fi relays
Extended       broker → Wi-Fi bridge → private LoRa link → remote relay → BLE displays
```

Relays open outbound connections. A display initiates its BLE connection. Content and status use the data path.
Enrollment and backup uploads use device HTTPS. The guest SSID displayed to visitors is independent.

A standalone installation works with a relay, browser and displays. It requires no broker, public Internet, account or central service. First bring-up works without any external panels. The onboard OLED shows diagnostics only. It has no display ID, enrollment or delivery acknowledgement.

Politburo is planned as an optional Rust service on a Debian VM. Integrations use its REST API. Politburo owns managed
desired content, operating settings and approvals. Relays initiate both TLS MQTT for normal fleet traffic and device
HTTPS for enrollment, archive uploads and recovery. Device listeners may be public. The pilot uses physical BLE
pairing and central approval of displays.
[Implementation plan](https://github.com/sjm42/hopaganda-politburo/blob/master/docs/implementation-plan.md)

The future bridge subscribes on behalf of assigned remote relays and forwards protected application messages. Wi-Fi commissioning precedes remote installation. See [radio scope](lora.md).

## Why these boundaries exist

| Decision | Consequence |
|---|---|
| Full replacements with increasing revisions | Queues can discard superseded content. A lost final update still needs retained state, retry or explicit reconciliation. |
| Postcard inside transport-specific framing | All endpoints are Rust. Compact bytes can cross Wi-Fi and a future radio link without sending MQTT on the radio. |
| Relay renders from data | Fonts and static labels stay on the relay. Large frames only cross the final BLE link. |
| One renderer on Linux and ESP32 | Previews can predict clipping, colours and QR layout using the same assets and metrics. |
| Display initiates check-in | Battery devices choose when to sleep. An always-powered relay advertises. Immediate remote wake-up is unavailable. |
| Durable directives on relay, compressed pixels on display | A relay recovers offline and a sign can redraw while disconnected. The standalone relay keeps its current compressed rendering in RAM. |

## Model and identity

A **relay** is a powered gateway. A **display** is an external sign bound to one relay. Use the factory base MAC as a six-byte ID within the appropriate namespace. Do not depend on a changing BLE advertisement address. Identity, proof of possession and administrative approval are distinct. Human names and site membership live primarily in Politburo.

A **content object** is reusable authoring data. A **directive** is a complete replacement for one target, including its revision. A **template** selects a versioned layout. A **frame** is a canonical, panel-sized array of palette indices. Content revisions, template revisions, configuration revisions, cryptographic counters and the wire version have different lifetimes.

Design for up to 64 associated external displays per relay, typically around twelve. Verify capacity with measured RAM, bond storage and check-in load. This is neither a wire limit nor a simultaneous connection count.

## From password change to pixels

1. An operator edits one shared Wi-Fi object. Later a scoped integration can patch just the password. Merge and validate at the authority and compare the resulting logical content.
2. Persist an actual change and assign new revisions. Return success for accepted state without waiting for physical displays. An unchanged submission keeps the meaningful timestamp and revision.
3. In the managed pilot, materialize one desired default per relay. On broker recovery republish the latest defaults
   from the database.
4. The relay validates the message, persists it and reports acceptance. It can continue serving a previous valid assignment if the desired one cannot yet be rendered. Keep diagnostics for the discrepancy.
5. On check-in, compare the known output identity with the sign's valid frame. Render on demand when needed. A sign can acknowledge a newer stored revision with identical pixels without receiving another frame or updating its last applied revision.
6. The sign stores and verifies its frame, disconnects, refreshes and reports completion on its next check-in. See [delivery contract](rendering.md).

When several updates arrive during a refresh, finish the active refresh and keep only the latest pending state. There is no expiry, playlist, forced priority update or scheduled password activation. Plan infrequent overnight rotations around check-in delays. Old guest access information may remain visible during outages.

## Ownership and precedence

| Responsibility | Standalone | Managed |
|---|---|---|
| Desired content and revision allocation | Relay, via REST/editor and optional MQTT | Politburo, via its API. The relay keeps a separate BLE frame revision. |
| Content during an outage | Local operation | Last usable cached central content |
| Display association | Local approval | Physical BLE pairing with central approval |
| Display timings and defaults | Local display overrides, then relay settings or firmware defaults | Politburo owns the operating policy and the relay reports what each display adopted. |
| Wi-Fi, IP and DNS | Local | Politburo owns each relay's Wi-Fi profiles and displays inherit them. The first join and emergency repair are local. Central changes revert to the last working set on failure. |
| Time | Local configuration | Central default with local override |
| Broker access and key policy | Local, if enabled | Enrollment and authorized updates |
| Physical reset | Available | Available |

All approved signs on a pilot relay inherit its one default and display policy. Explicit `Blank` clears the
content of that default. A managed relay remains managed through a network outage and serves the last usable
central state. Green-button check-ins continue over BLE.
[Enrollment](enrollment.md) covers changes of ownership.

## Out of scope

No cloud requirement, mDNS, Docker, CI setup, network-controller integration, uploaded graphics or fonts, general scripting, general mesh routing, OpenDisplay compatibility, meter software or Media HAT. No dependence on secure boot or flash encryption initially. Development BLE firmware transfer is part of standalone 1.0.0. Managed OTA and runtime templates are deferred. [Display OTA analysis](../development/display-ota.md) Keep future interfaces small until there is hardware evidence for more.
