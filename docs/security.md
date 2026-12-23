# Security, backups and recovery

**Baseline plus experiments.** The company operates the server, relays and signs. Visitors can see displayed information. Protect infrastructure access, update authority and message integrity. Physical extraction, invasive attacks and reflashing stolen boards are outside the initial threat model. Secure boot and flash encryption are off initially. A filesystem or flash copy can expose secrets.

## Connections and authority

- Treat content intended for signs, including guest Wi-Fi values and QR contents, as visible to people on site.
  Keep that data separate from credentials that grant administrative, broker or infrastructure access. Managed
  transport still authenticates the publisher and protects the authority to change what signs show.
- Keep administration on the infrastructure network. A standalone administrator may enable browser login and token authentication. Public status omits credentials, keys and content. Restrict changes, hardware diagnostics, OTA and any secret-bearing export independently of public status.
- Use device HTTPS for [enrollment](enrollment.md), backup uploads and credential/recovery operations. Use MQTT over
  TLS for managed content, settings and reporting. Require TLS 1.3 and HTTP/1.1 on both HTTPS listeners. Relays
  negotiate TLS 1.3 with the broker, which also accepts TLS 1.2.
  Allow both device listeners to be reached from public site
  networks. Scope separate HTTPS and broker credentials to the approved relay. Disable anonymous broker access.
  Central administration and archive retrieval use a separate operator HTTPS port with private access by default.
  Keep broker callbacks private.
- Use ESP-IDF's mbedTLS with TLS 1.3 for the relay's managed HTTPS and MQTT connections. Qualify both trust
  configurations and the memory budget on the board. C libraries are acceptable where Rust offers no mature
  equivalent.
- Credentials for infrastructure Wi-Fi and admin token hashes may travel over the per-relay MQTT connection, which
  is TLS-protected, authenticated and limited to that relay's topics. Displays inherit their relay's WPA-Personal
  profiles, so a sign holds the site's Wi-Fi credentials. [Managed TLS implementation spec](https://github.com/sjm42/hopaganda-relay/blob/master/notes/firmware-design.md#managed-tls-and-psram-implementation-spec)
- A remote relay is authorized through its bridge. Both ends of a LoRa pairing share a 256-bit key set with their admin
  tokens; packets are encrypted and authenticated with keys derived from it for each session. The bridge can read and
  change what passes through it, like settings with admin token hashes, so it is trusted with its remote relays as with
  itself. So do its backups and the Service Wi-Fi's password; its own Wi-Fi passwords
  travel only inside a backup. The digest of its firmware comes this way, so the network it is fetched over need not be
  trusted. Its download token opens those files and nothing else.
- Use trust on first use only during an operator-started HTTPS enrollment. Stage and then commit the self-signed
  certificate pin. Limit new pending attempts to a short operator-opened window. The relay-generated code is a
  visual comparison before the despot's explicit approval. First-contact TLS
  impersonation remains possible unless the operator independently verifies the full device certificate fingerprint.
  Reject later certificate changes until explicit local re-enrollment. Provision MQTT trust through approved HTTPS
  enrollment and verify it independently on each connection. [TOFU model](https://www.rfc-editor.org/rfc/rfc7435.html)
- Bootstrap UTC from configurable local SNTP, optionally on the same VM. A saved timestamp or build date is at most a lower bound. Keep working offline while time is unknown. Check certificate dates once time is available and never globally disable verification. Ordinary SNTP is unauthenticated. A later authenticated time correction is useful.
- Keep Politburo's revocation journal on its VM outside the main database. Replay it on a database-only restore.
  A full VM rollback requires the despot to review later revocations before accepting restored credentials.
  [Politburo recovery](https://github.com/sjm42/hopaganda-politburo/blob/master/docs/deployment.md#local-and-host-recovery)
- Use authenticated BLE pairing (LE Secure Connections with passkey entry) and bonding plus confirmation and explicit authorization. See the [BLE link](link.md). A trusted relay renders plaintext. No Politburo-to-panel end-to-end encryption is required. Evaluate application protection above BLE separately. A remote bridge may forward opaque traffic between authority and remote relay.

## Full configuration backup and restore

**Required for development. Production availability remains an explicit policy decision.** A complete backup contains the private keys. Redaction belongs to ordinary reads and diagnostics. Do not silently drop secrets from a full backup.

| Surface | Intended data |
|---|---|
| Status, ordinary settings reads, support report | Versions, network state, counters, sanitized settings, caller-visible errors |
| Display and ordinary event logging | Displayable text, guest SSID/password and QR data may appear. Prefer concise events. Treat logs containing visitor data accordingly. |
| Full configuration backup | All configured profiles, Wi-Fi secrets (the relay's own and those it gives displays), local authentication data (token hashes), broker credentials, pins, private identity and application keys, current and transitional key metadata, counters, bindings, display associations and BLE bonds with their keys, settings, welcome/default content, assignments and durable input state |

Never log infrastructure secrets, dump a complete configuration in a debug formatter or attach a backup to diagnostics. Keep ordinary settings reads write-only for secret fields. If an event contains visitor data, omit or sanitize it in a public or sanitized report. Exclude real records and exports from Git.

Relay administrator operations include `POST /api/v1/backup` and `POST /api/v1/restore`. Development must support
an intentional full round trip even for private keys. Require explicit administrative access over a protected
connection or controlled local maintenance path. Reauthenticate for handling a full archive. Public status,
content grants and network recovery alone do not authorize an export or restore. Avoid caching responses or putting
credentials in URLs. Use protected storage for the exported artifact. A full backup carries the credentials needed
to take over that relay's identity.

Relays automatically upload their own full archives over authenticated HTTPS. The trusted Politburo host stores
the original archives with restricted file permissions and despot-only retrieval. Keep recovery copies under the
normal infrastructure backup controls. The despot operates the central archive and the relay administrator performs
the restore locally. A managed relay restored from an old archive must
reconcile with Politburo's current default before serving it as current. Keep recovery material available even
when the central host is unavailable. [Archive and recovery design](https://github.com/sjm42/hopaganda-politburo/blob/master/docs/service.md#relay-backup-archive)

Use identity takeover for failed relay hardware. The replacement reuses the archived MQTT and device HTTPS
credentials and needs no re-enrollment. Keeping the old unit off the network is the operator's responsibility.
If a relay is stolen, revoke and disconnect it,
then enroll a replacement under its own device ID with fresh service credentials and new display bonds. The despot
can assign the replacement the old relay's site and desired content in Politburo.

1. Export a consistent, versioned snapshot with device ID, model, schema, firmware version and integrity information. Include all application-owned configuration and private key material, with a manifest of any unavailable hardware-bound values. Firmware binaries, transient logs and inherent eFuses are outside a configuration backup.
2. Validate authorization, size, integrity, identity, version and cross-record consistency before changing anything. Use a staged write and recoverable commit. Default to same-device restore. A replacement restore is the deliberate exception: the replacement takes over the backed-up identity, device ID and MAC addresses included, with its associations and bonds, so displays and the broker carry on without enrolling again. It is meant for hardware that replaces a relay taken out of service. Never run two relays with one identity; a factory reset of the replacement returns it to its own identity.
3. Restore settings and associations, then reconcile desired revisions and broker access. A backup may contain outdated sequence counters. Never resume encryption with a key and counter range that might already have been used. Require fresh keys or a proven non-rollback counter before transmitting. Keep safe local operation available meanwhile.
4. Exercise export → reset → restore with dummy credentials. Verify the private fields really round-trip before rekey, invalid imports leave the old state intact, interrupted imports recover, and ordinary diagnostics contain no infrastructure secrets. This management operation is separate from uploading arbitrary files, images or fonts.

## Experimental application protection

Evaluate pure Rust first, separately from the TLS and MQTT baseline. No dependency on esp-pqc. Candidate primitives include a reviewed hybrid X25519 + ML-KEM-768 construction, ML-DSA-65 for identity authentication, HKDF-SHA-256 and ChaCha20-Poly1305. [ML-KEM](https://csrc.nist.gov/pubs/fips/203/final) and [ML-DSA](https://csrc.nist.gov/pubs/fips/204/final) have distinct jobs. A KEM alone does not authenticate peers. [X-Wing](https://docs.rs/crate/x-wing/latest) is an evaluation candidate with its own draft and audit caveats. Do not mistake it for the [TLS hybrid group](https://www.rfc-editor.org/rfc/rfc10024.html).

No cipher suite, handshake transcript or application envelope is frozen. Use established constructions and test vectors. Review peer authentication, key confirmation, directional separation, replay rules, downgrade resistance, RNG, target-specific timing and error handling before activation. Measure release image size, internal heap, task stack, PSRAM and latency on the S3. Do not claim production post-quantum security from algorithm selection.

- Perform expensive enrollment over Wi-Fi/HTTPS. Protect subsequent compact messages with separate, persistent application traffic keys. Authenticate relevant routing context and key generation. Do not reuse MQTT session secrets as durable content keys.
- Reserve outgoing sequence ranges durably **before** sending. On reboot skip unused values. Keep a separate incoming replay policy and distinguish duplicate transport delivery from fresh commands. Content revisions are unsuitable cryptographic counters. See [RFC 8439 `4](https://www.rfc-editor.org/rfc/rfc8439.html#section-4) and [RFC 8613 Appendix B](https://www.rfc-editor.org/rfc/rfc8613.html#appendix-B).
- Default to monthly rotation, configurable with manual rekey. Offline nodes catch up at reconnect. Stage the next generation, confirm installation and republish retained state under the new keys before retiring old material. Restrict overlap to the transition. On database rollback, establish fresh contexts and reconcile revisions before resuming.
- Treat insecure development OTA as an explicit exception. Compromising an update path defeats application protection. See the [ESP-IDF security overview](https://docs.espressif.com/projects/esp-idf/en/stable/esp32s3/security/security.html).
