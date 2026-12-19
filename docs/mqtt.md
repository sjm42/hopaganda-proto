# MQTT mapping

**Draft topic contract.** Use MQTT 3.1.1 over TCP with verified TLS for managed connections. Standalone MQTT is optional. Permit plaintext only for explicit standalone development. No broker-specific feature belongs in device firmware.

A relay has one client ID derived from its full factory ID. Bind that ID to its account. Use configurable root `hopaganda/v1` and twelve lowercase hex digits for `R` (relay) or `D` (display). Standalone authors can use browser, REST or MQTT. Managed integrations only use Politburo's API.

## Implemented subset

The standalone relay subscribes to its own `relay/R/set`, `relay/R/set/json` and `relay/R/set/text`. It publishes
relay availability, status, telemetry and default acceptance. BLE display state is visible in the relay UI/API.
The display MQTT routes, managed authority and provisioning below are planned. The first managed release reuses
the relay default route and the one-frame BLE delivery path.
[Managed pilot plan](https://github.com/sjm42/hopaganda-politburo/blob/master/docs/implementation-plan.md)

## Managed pilot

Use a dedicated managed root, a static account per relay and the direction-specific permissions below. The relay
accepts only its own central default on `relay/R/set`. Existing local BLE associations determine which signs receive
the relay's default. Per-display content routes in the general topic table are for later work.

| Topic | Publisher | Payload | QoS | Retain |
|---|---|---|---:|---|
| `relay/R/set` | Politburo | v1 Content with relay target and central revision | 1 | Yes |
| `relay/R/sync/request` | Relay R | Bounded request with a fresh correlation ID and highest accepted central revision | 1 | No |
| `relay/R/sync/reply` | Politburo | Echoed correlation ID and current v1 Content | 1 | No |
| `relay/R/reported` | Relay R | v1 Report acknowledging the durable central default | 1 | Yes |
| `relay/R/availability`, `relay/R/status` | Relay R | Broker presence and relay status, including fallback state | 1 | Yes |
| `relay/R/display/D/status` | Relay R | Per-sign check-in and last confirmed central progress, with observation time when known | 1 | Yes |

Freeze the sync envelope and status schema before implementation. Request IDs are unique across reconnects and
relay restarts. Accept a reply only for the current outstanding request within its lifetime. Retry synchronization
after a connection or service loss. A recent successful reply demonstrates Politburo is reachable. A retained
default or a live broker connection can never confirm handback by itself. A recovering authority with publication
paused also withholds successful sync replies. A fresh reply with the same central revision can restore central
authority if its record matches and is usable. Lower revisions or conflicting records keep fallback in effect
and surface a diagnostic.

Report a sign's central progress only when its BLE frame revision and fingerprint match a known central offer.
A local fallback uses the same BLE flow with separate frame identity. Verify relay ID, target, route and expected
revision when ingesting reports. Treat retained status as prior evidence and preserve last known application when
newer acceptance or storage reports arrive.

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
| `relay/R/config`, `display/D/config` | Versioned settings, later | 1 | Yes |
| `relay/R/command` | Authorized one-time management, later | 1 | No |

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
