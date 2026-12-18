# MQTT mapping

**Draft topic contract.** Use MQTT 3.1.1 over TCP with verified TLS for managed connections. Standalone MQTT is optional. Permit plaintext only for explicit standalone development. No broker-specific feature belongs in device firmware.

A relay has one client ID derived from its full factory ID. Bind that ID to its account. Use configurable root `hopaganda/v1` and twelve lowercase hex digits for `R` (relay) or `D` (display). Standalone authors can use browser, REST or MQTT. Managed integrations only use Politburo's API.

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

Use typed Postcard messages for managed data inside the negotiated protection profile. Broker-generated availability is advisory. Never use it to authenticate a device. In managed operation Politburo expands shared assignments into effective per-display states. A default is for inheritance, never a competing per-display override. The broker grants the assigned relay or designated bridge only its necessary topics.

## Standalone acceptance

For example, `hopaganda/v1/relay/001122334455/set/text` can receive `# Welcome` followed by a newline and a visitor message. The JSON suffix takes the REST content body. The unsuffixed topic takes [Postcard](protocol.md). All three enter the same content manager.

1. Bound, authenticate as applicable, validate, and normalize the input. Reject mismatched targets. Unknown display IDs do not implicitly enroll. Keep one effective desired state per target.
2. Keep the last accepted source fingerprint **per exact topic** across reboot. The key includes the root, target and input format suffix. Compare exact original payload bytes (including any source revision), or a stable collision-resistant digest of those bytes. Treat persisted fingerprints as private input state. Do not use the normalized local directive as the fingerprint. For a retained delivery matching that fingerprint, ignore the replay, even after a later REST edit. Use stable publication revisions where available. Do not compare independent publisher revisions with local revisions.
3. Process fresh live publications in arrival order, including a deliberate repeat after an intervening edit. Identical current logical content costs no new content revision. Update changed input bookkeeping as needed. Commit source state and desired state consistently before reporting success.
4. Distinct unseen retained inputs after an outage are resolved in arrival order. Cross-topic publication chronology cannot be recovered. A publisher that needs ordering should use one authoritative topic. A zero-byte retained publish removes a broker record. It never means blank or remove override.

Example test: retain A, accept B through REST, reboot and redeliver A. B survives. A new live A can intentionally replace B. Replay each topic independently. Repeated QoS 1 messages must not trigger extra physical refreshes.

These rules follow the [MQTT 3.1.1 RETAIN and delivery semantics, sections 3.3 and 4.3](https://docs.oasis-open.org/mqtt/mqtt/v3.1.1/os/mqtt-v3.1.1-os.html). A broker acknowledgement alone does not establish durable application acceptance or physical refresh.

## Connection lifecycle

Set a retained QoS 1 Last Will of `offline` before connecting. Publish `online` after connection and subscriptions, and `offline` before graceful disconnect. Resubscribe and reconcile state after reconnect. Retry inside the MQTT service indefinitely with jittered exponential backoff from roughly 1 to 60 seconds. Keep the local UI and cached content working. A broker outage is never a reset condition.

Defaults are heartbeat every 60 s, full telemetry every 300 s, display telemetry at check-in, immediate state transitions and rate-limited errors. Report settings, limits, battery, last applied revision and refresh reason only as applicable. A new acceptance does not erase the last applied report.

Politburo stores desired state even while disconnected, collapses pending updates and republishes all current assignments on broker recovery. Clear obsolete retained records on removal. Reissue authorized content under current keys during rotation or re-enrollment. Do not rely on retention to cross key generations. Verify with a broker restart, lost final publish, duplicate delivery, conflicting writers and an offline subscriber.
