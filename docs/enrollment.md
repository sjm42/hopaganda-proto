# Enrollment and ownership

**Design.** Initial infrastructure Wi-Fi and the Politburo device URL are configured locally. Relays enroll
over HTTPS on a configured nonstandard port, using trust on first use and manual approval. The device service
can be reached over the public Internet. Human operators use a separate HTTPS listener.
[Deployment plan](https://github.com/sjm42/hopaganda-politburo/blob/master/docs/deployment.md)

## Relay lifecycle

| State | Entry | Allowed actions |
|---|---|---|
| Setup | Factory reset or no valid profile | Protected setup AP, local configuration |
| Standalone | Working local configuration | Local editor, REST, optional broker input, local display approval |
| Pending | Operator starts enrollment against the permanent device HTTPS URL | Remember the first certificate for the pending attempt and wait for despot approval |
| Managed | Approval and complete validated configuration committed | Central content and settings, outbound MQTT and HTTPS, local diagnostics and connectivity recovery |
| Managed offline | Loss of central connectivity | Serve cached central content/settings to approved displays and retry |
| Revoked | The despot confirms the relay ID and reason | Deny MQTT and device HTTPS access and immediately request active MQTT disconnection |

[Pilot decisions](https://github.com/sjm42/hopaganda-politburo/blob/master/docs/decisions.md)

A loss of Wi-Fi, NTP, broker or Politburo never returns a managed device to standalone authority. Revocation does
not erase anything already on a disconnected device. The relay accepts no local policy change during an outage.

## Commission a relay

1. Configure infrastructure Wi-Fi locally. The despot opens enrollment for 15 minutes. This gates new requests
   on the device HTTPS enrollment route. The listener remains up for approved relays and their normal operations.
   Open the local relay admin GUI and start enrollment with the permanent device HTTPS URL, including its port.
2. The relay saves the first HTTPS certificate as a candidate pin for this attempt and the configured host and port.
   Check the URL hostname and certificate validity. On retries require the same certificate. The relay GUI shows
   the full observed device fingerprint for optional comparison against a trusted source.
3. Generate a six-digit confirmation code at the relay. Send it with the factory ID, model, capabilities and
   versions in the enrollment request. Offer the relay's current display names, Wi-Fi profiles and token hashes
   so the despot can import them as the initial central values.
   Use a separate high-entropy secret for the pending session. The local
   relay page and the despot's pending row both show the code. The despot compares the displayed code and relay ID
   and clicks **OK** on that row. Keep codes and pending session secrets out of logs.
4. Only the original pending session can collect the approved configuration. Give it the managed identity,
   policy, HTTPS device credential (a random 32-byte bearer token), broker address, broker trust and a separate
   MQTT username and password. Politburo stores both credentials hashed. Apply attempt expiry and idempotent
   retry. A pending attempt has its own expiry. Reject enrollment of an identity that is already active. A relay
   replaced from its archive is not a new enrollment: it reuses the archived identity and credentials.
5. Test both connections before committing managed mode and the device certificate pin. Preserve the old working
   mode until the transition commits. A change to the candidate certificate aborts the attempt. After management
   starts, changing the trust pin requires deliberate local action. Disable local authoring, local managed settings
   changes and standalone MQTT authoring.
6. Submit existing BLE associations for Politburo approval over device HTTPS. Retain their local bonds while
   approval is pending. A pending sign looks like a freshly paired sign with no content. Approved signs can
   receive the current central default and settings. An outage alone does not clear displayed pixels.

Physical recovery permits repairing network reachability and restoring a local relay archive. It does not let the
operator select a different content or management authority. Trust replacement after a lost server key is an explicit
authenticated maintenance or re-enrollment procedure.

The six-digit check is operator confirmation of the pending request and has no independent authority over the
TLS identity. TOFU accepts the risk of impersonation on first contact. When first-contact authentication is
needed, verify the full device endpoint fingerprint using the operator GUI on a known management connection or
an independent host-console record. [TOFU model](https://www.rfc-editor.org/rfc/rfc7435.html)

## Bind a display

The relay advertises as BLE peripheral and GATT server. The waking display scans as central and initiates the
connection. During physical enrollment only explicitly enabled relays are candidates. Confirm the selected pair
with passkey entry. The display shows a six-digit code and the operator types it on the relay. The
[BLE link](link.md) defines pairing and bonding.

The relay records the factory ID, model, physical dimensions, pixel format and palette, power capabilities and
firmware version. In standalone mode the local operator completes enrollment. In managed mode the relay submits the
pending association to Politburo over device HTTPS, as it did its own enrollment, before granting managed content
and settings. Bind the approval to that relay and pairing attempt. Keep the pending decision distinct from a
transport failure. A sign belongs to one relay and can change relays through physical reassociation.

## Removal and return

In the pilot, remove a sign with the relay's ordinary **Remove** and take it down. Politburo marks it retired.
Blank retirement through Politburo is deferred. When added, keep the BLE route while delivering a blank
frame without a status overlay and waiting for the sign to confirm application. Complete disassociation after the
sign has persisted its blank retirement state. A disconnected sign remains pending retirement and may still show its
old pixels. The despot may sign off a lost or stolen sign as blank unconfirmed and remove it from active lists.
Withdraw approval and keep history. Require deliberate local pairing and central approval to readmit it.
[Retirement design](https://github.com/sjm42/hopaganda-politburo/blob/master/docs/service.md#retire-a-sign)

A full reset clears credentials, bonds, managed status, configuration and cached content. Preserve factory identity and
installed firmware. Complete interrupted deletion on the next boot. On an e-paper sign physically replace old pixels
with an enrollment screen. Development images may restore compiled network defaults. [Restore boundaries](security.md)
