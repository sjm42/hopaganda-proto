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
| Revoked | Politburo's device listener refuses the device token | Serve cached state, show the refusal locally, retry hourly |
| Decommissioned | Operator leaves managed mode locally | Standalone authority returns; the page reminds the operator to remove the relay in Politburo |

[Pilot decisions](https://github.com/sjm42/hopaganda-politburo/blob/master/docs/decisions.md)

A loss of Wi-Fi, NTP, broker or Politburo never returns a managed device to standalone authority. Revocation does
not erase anything already on a disconnected device. The relay accepts no local policy change during an outage.

### Managed-mode states (draft)

The relay reports its mode in `relay/R/status` as `standalone`, `pending`, `managed`, `managed_offline`, `revoked`
or `decommissioned`.

**What a managed relay stores.** Besides its standalone record: the mode; the device URL and the pinned device
certificate fingerprint; the device token; the MQTT access (URI, username, password, broker CA); the accepted
`relay/R/config` and `relay/R/displays` payloads with their revisions, as exact bytes; the central content and its
revision; the last working Wi-Fi profile set; unsent display pairing submissions; and the digest of the last
acknowledged backup. All of it is in the full backup. A pending attempt (code, session secret, candidate pin and
collected but unconfirmed credentials) stays in RAM: a reboot abandons it and leaves the previous mode.

**Transitions.**

| From | To | When |
|---|---|---|
| Standalone, Decommissioned, Revoked | Pending | The operator starts enrollment on the admin page with the device URL |
| Pending | Managed | Credentials collected, MQTT connected with them, `confirm` answered 204; then committed |
| Pending | Previous mode | Rejected, expired, certificate changed, cancelled, reboot or a failed commit |
| Managed | Managed offline | MQTT disconnected; back to Managed when it reconnects |
| Managed, Managed offline | Revoked | The device listener answers `unauthorized` to the device token |
| Revoked | Managed | The device listener accepts the token again, for example after a database restore was corrected |
| Managed, Managed offline, Revoked | Decommissioned | The operator decommissions with the admin token and a typed confirmation |
| Any | Setup | Factory reset: credentials, pin, cached central state and bonds are erased |

The broker denies every login while Politburo is down, so refused MQTT credentials alone are an outage, not a
revocation: the relay stays Managed offline and shows "broker refused credentials". After 10 minutes of refusals it
makes the [revision check](device-api.md#revision-check), whose answer settles which it is. Decommissioning deletes
the credentials and pin, keeps the cached content, displays and bonds, stops sending the managed flag to displays
and unlocks local authoring. It does not tell Politburo; the despot revokes or removes the relay there.

**Locks while Managed, Managed offline or Revoked.**

| Function | Managed behaviour |
|---|---|
| Content editor, REST content writes, standalone MQTT `set`, `set/json`, `set/text` | Refused with a "managed" reason; the relay no longer subscribes to the standalone topics |
| Relay time zone, hostname, NTP server, OLED timeout, reporting intervals, Wi-Fi profiles, admin token | Read-only, from `relay/R/config`. Exception: a local Wi-Fi override by the relay's administrator, reported as such |
| Display firmware URL, offer and force | Replaced by the package `relay/R/config` names, fetched from Politburo; no local URL |
| Display defaults and display names | Read-only, from `relay/R/config` and `relay/R/displays` |
| Display enrollment window and passkey pairing | Allowed; a new pairing is submitted over device HTTPS and gets no content until approved |
| Display **Remove** | Allowed; the despot marks the display retired in Politburo |
| Relay firmware | From the image `relay/R/config` names, fetched from Politburo; local OTA by URL only in the recovery AP |
| Diagnostics, maintenance requests | Allowed |
| Full backup download and archive restore | Allowed with the admin token |
| Recovery AP | Network repair, archive restore and relay OTA by URL only |
| Factory reset with the USER button | Allowed |

Imported relay hostnames and display names follow the [settings hostname rule](link.md#settings-record), as do
names submitted with new display pairings. Empty names use the device default. A dot makes the name a domain
name. Underscores are outside DNS hostname syntax, and some DHCP servers ignore names containing them.

Enrollment imports use the same POSIX TZ grammar and Wi-Fi CA text rules as
[managed relay settings](mqtt.md#relay-settings-and-display-records).

**Restore.** An archive restores the mode and credentials it contains. A restored managed relay starts Managed
offline and makes the revision check before it acts on retained payloads. Restoring a standalone archive returns
the relay to standalone: local administrators with the admin token and physical access are trusted, and the despot
sees the relay's status change. Replacement hardware restored from a managed archive takes over the identity and
credentials; keeping the original unit off the network is the operator's responsibility.

## Commission a relay

1. Configure infrastructure Wi-Fi locally. The despot opens enrollment for 15 minutes. This gates new requests
   on the device HTTPS enrollment route. The listener remains up for approved relays and their normal operations.
   Open the local relay admin GUI and start enrollment with the permanent device HTTPS URL, including its port.
2. The relay saves the first HTTPS certificate as a candidate pin for this attempt and the configured host and port.
   Check the URL hostname and certificate validity. On retries require the same certificate. The relay GUI shows
   the full observed device fingerprint for optional comparison against a trusted source.
3. Generate a six-digit confirmation code at the relay. Send it with the factory ID, model, capabilities and
   versions in the enrollment request. Offer the relay's current display names, Wi-Fi profiles and token hashes
   so the despot can import them as the initial central values. A bridge names its
   [remote relays](#remote-relays-over-lora) with theirs.
   Use a separate high-entropy secret for the pending session. The local
   relay page and the despot's pending row both show the code. The despot compares the displayed code and relay ID
   and clicks **OK** on that row. Keep codes and pending session secrets out of logs.
4. Only the original pending session can collect the approved configuration
   ([routes](device-api.md#enrollment)). Give it the managed identity, policy, HTTPS device credential (a random
   32-byte bearer token), broker address, broker trust and a separate MQTT username and password. Politburo stores
   both credentials hashed. Apply attempt expiry and idempotent retry. A pending attempt has its own expiry. Reject
   enrollment of an identity that is already active. A relay replaced from its archive is not a new enrollment: it
   reuses the archived identity and credentials.
5. Test both connections before committing managed mode and the device certificate pin. Preserve the old working
   mode until the transition commits. A change to the candidate certificate aborts the attempt. After management
   starts, changing the trust pin requires deliberate local action. Disable local authoring, local managed settings
   changes and standalone MQTT authoring.
6. The despot's approval covers the displays shown with the request, unless the despot unticks that. Submit other
   BLE associations for Politburo approval over device HTTPS, and retain their local bonds while approval is pending. A pending sign looks like a freshly paired sign with no content. Approved signs can
   receive the current central default and settings. An outage alone does not clear displayed pixels.

Physical recovery permits repairing network reachability and restoring a local relay archive. It does not let the
operator select a different content or management authority. Trust replacement after a lost server key is an explicit
authenticated maintenance or re-enrollment procedure.

The six-digit check is operator confirmation of the pending request and has no independent authority over the
TLS identity. TOFU accepts the risk of impersonation on first contact. When first-contact authentication is
needed, verify the full device endpoint fingerprint using the operator GUI on a known management connection or
an independent host-console record. [TOFU model](https://www.rfc-editor.org/rfc/rfc7435.html)

## Remote relays over LoRa

A relay can be deployed where there is no network, paired over LoRa with one that has it, its bridge. That is always a
deliberate choice at both relays, never a fallback for lost Wi-Fi. One bridge serves up to 8 remote relays, and its own
BLE displays as before.

- **Enrollment follows the bridge.** [Pairing](https://github.com/sjm42/hopaganda-relay/blob/master/docs/api.md) takes the
  bridge's admin token and a code from the remote relay's own screen, and the despot approved the bridge.
  So an enrolled bridge has its remote relays enrolled without further approval: those paired before its own enrollment,
  and later ones as they are paired. The bridge's enrollment request names the first with their displays, as each relay
  tells its bridge about itself once they are paired. The despot sees and approves the whole chain at once. One the
  bridge has not heard from since its start is named without details and joins later. The remote relay is locked like
  any managed one and holds no credentials.
- **Politburo treats it as a relay of its own**, with its own content, settings, displays and commands. It starts with
  its local settings, the displays approved with the chain, any others pending, and the bridge's site and default
  content where it has none. Its own
  Wi-Fi, if any, stays a local matter. Its backups go over LoRa too. Its firmware does not: it is fetched over that Wi-Fi
  or, without one, over a [Service Wi-Fi](mqtt.md#remote-relays) during a visit.
- **A relay has one way to Politburo.** One enrolled by itself cannot be paired as a remote relay. A remote relay that
  gets a connection of its own is unpaired first and then enrolls as usual.
- **Removal.** Revoking it in Politburo leaves its content and locks in place. Restoring the revoked identity requires
  direct Wi-Fi enrollment and operator approval. Ending the pairing at the remote relay, or decommissioning it there,
  returns it to local control. Ending it at the bridge leaves an enrolled remote relay managed but unreachable. It can
  then be paired with another bridge and keeps its place in Politburo.
- **The bridge's fate.** While the bridge is offline or revoked, its remote relays show their last content. When it is
  decommissioned, it takes them along at the next exchange and passes its own content on to them.

[Routes](device-api.md#remote-relays) · [Topics](mqtt.md#remote-relays)

## Bind a display

The relay advertises as BLE peripheral and GATT server. The waking display scans as central and initiates the
connection. During physical enrollment only explicitly enabled relays are candidates. Confirm the selected pair
with passkey entry. The display shows a six-digit code and the operator types it on the relay. The
[BLE link](link.md) defines pairing and bonding.

The relay records the factory ID, model, physical dimensions, pixel format and palette, power capabilities and
firmware version. In standalone mode the local operator completes enrollment. In managed mode the relay submits the
pending association to Politburo over device HTTPS, as it did its own enrollment, before granting managed content
and settings. The despot can instead type the display's code in Politburo, which opens the relay's window with a
[`pair` command](mqtt.md#commands); the typed code is then the approval, and the submission names the command. Bind the approval to that relay and pairing attempt. Keep the pending decision distinct from a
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
