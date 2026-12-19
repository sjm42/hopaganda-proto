# Enrollment and ownership

**Design.** Initial Wi-Fi provisioning is local. The first managed pilot uses manual relay commissioning with
preconfigured broker trust, per-relay credentials and local BLE pairing. The lifecycle below describes the planned
HTTPS enrollment workflow. Infrastructure Wi-Fi credentials are separate from visitor content.
[Pilot plan](https://github.com/sjm42/hopaganda-politburo/blob/master/docs/implementation-plan.md)

## Relay lifecycle

| State | Entry | Allowed actions |
|---|---|---|
| Setup | Factory reset or no valid profile | Protected setup AP, local configuration |
| Standalone | Working local configuration | Local editor, REST, optional broker input, local display approval |
| Pending | Operator supplies a permanent HTTPS enrollment URL | Introduce device, verify server and wait for approval |
| Managed | Approval and complete validated configuration committed | Central content and settings, outward MQTT, local diagnostics and network recovery |
| Managed offline | Loss of Politburo reachability | Serve cached content or an admin's temporary local fallback. Retry central reconciliation. |
| Revoked | Authority disables device | Deny broker access and new managed traffic, mark dependants disconnected |

A loss of Wi-Fi, NTP, broker or Politburo never returns a managed device to standalone authority. Revocation does not guarantee erasure of anything already on a disconnected device. There is no remote wipe requirement.

## Commission a relay

1. Configure Wi-Fi locally. For a future remote radio relay do this at the workbench before assigning its bridge.
2. Enter the permanent Politburo URL. No one-time enrollment URLs. Establish first trust as described in [security](security.md). Generate local device credentials and send factory ID, public identity, model, capabilities and versions.
3. Politburo lists a pending request. Compare the same short confirmation code on OLED and admin UI. Bind it to the request, both identities and fresh handshake data. An optional full fingerprint is available. The authenticated operator explicitly accepts or rejects. Expired attempts cannot be reused.
4. Approval supplies the relay name, management policy, trusted authority, broker endpoint/port, TLS trust, per-relay credentials and client ID, topic scope, security parameters, NTP defaults, rotation policy and telemetry cadence. Keep private identity material local to the intended peer except authorized backup.
5. Stage and validate a complete configuration before switching authority. Retry an interrupted exchange idempotently. Never combine partial credentials with active settings. Keep the old working mode until the transition commits. Disable standalone MQTT authoring. Local admin edits during an outage use the temporary fallback path.
6. Submit existing standalone display associations for approval. Retain the local bonds while approval is pending. Central approval is required for managed content. Do not erase existing visible content simply because the server is temporarily unreachable.

Physical recovery permits Wi-Fi profiles, enterprise authentication, IP, DNS and time-server changes only. It cannot change the authority, broker credentials, trusted identity, keys or content. Full re-enrollment requires a confirmed local reset.

## Bind a display

The relay advertises as BLE peripheral and GATT server. The waking display scans as central and initiates the connection. During physical enrollment only explicitly enabled relays are candidates. Confirm the selected pair with passkey entry: the display shows a six-digit code and the operator types it on the relay. Use LE Secure Connections pairing and persistent bonding. An advertised address is not proof of identity. See the [BLE link](link.md) for the exact sequence and messages.

The relay records the factory ID, model, physical dimensions, pixel format and palette, partial-refresh support, power/battery/button capabilities and firmware version. Refresh capabilities after relevant upgrades. Report unsupported models once and leave them inactive.

In standalone mode the local operator can complete enrollment without a broker. In managed mode send the new ID and capabilities to Politburo and wait for acceptance. On rejection the sign forgets the association, clears pending pairing data and returns to enrollment. On approval apply the current inherited state. One sign belongs to one relay. Moving it or replacing the relay can require physical reset and pairing again.

## Removal and return

Remove active individual overrides on removal by default. Keep useful delivery history. The same authority may recognize returning hardware and reapply its current house rules after approval. No additional enrollment generation is necessary solely to prevent familiar content returning. A new cryptographic identity still requires fresh approval and new traffic keys. A different authority has its own trust and content namespace.

A full reset clears credentials, bonds, counters, managed status, configuration, cached content and downloaded template state. Preserve factory identity and installed firmware. Complete interrupted deletion on the next boot. On an e-paper sign physically replace old pixels with an enrollment screen. Development images may restore compiled network defaults. See [restore boundaries](security.md).
