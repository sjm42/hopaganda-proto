# Device HTTPS interface

**Draft contract for the managed pilot.** Relays call Politburo's device listener for enrollment, display pairing
approval, backup upload and the revision check. Content, settings and status travel over [MQTT](mqtt.md#managed-pilot).
Types and validation live in `hopaganda_proto::managed` (feature `json`); the vectors below are tested in
`tests/managed.rs`. All IDs, names and secrets shown are fictional.
[Enrollment](enrollment.md) · [Pilot decisions](https://github.com/sjm42/hopaganda-politburo/blob/master/docs/decisions.md)

## Transport

- HTTPS with TLS 1.3 only and HTTP/1.1, on the configured device port, for example 63749. Base path `/device/v1`.
  The relay pins the listener's certificate at enrollment and requires it afterwards.
- JSON bodies are UTF-8 `application/json`, at most 16 KiB, or 128 KiB for an enrollment request. Unknown and duplicate fields are refused. The backup
  upload is `application/octet-stream`, at most 256 KiB. Reject an oversized body before reading all of it.
- Authentication is `Authorization: Bearer <secret>`. A secret is 32 random bytes as 43 unpadded base64url
  characters. The relay generates the **session secret** for one pending enrollment; it authenticates only the
  enrollment poll and collect. Politburo issues the **device token**; it authenticates every other route. Politburo
  stores SHA-256 digests of secrets, never the secrets. Secrets never appear in URLs or logs.
- Every route is safe to repeat. Retry failures with exponential backoff from 5 s to 5 min with full jitter, and
  honour `Retry-After` on 429 and 503. Use a 15 s connect-and-handshake timeout and a 30 s request timeout, 120 s for
  the backup upload.
- An error is a status code and a body `{"error":"<code>"}`. A relay acts on the code, not on any text.

| Code | Status | Meaning |
|---|---:|---|
| `invalid` | 400 | Malformed body or a value out of range |
| `unauthorized` | 401 | Missing, unknown, expired or revoked secret |
| `rejected` | 403 | The despot rejected this enrollment |
| `enrollment_closed` | 403 | No enrollment window is open |
| `not_found` | 404 | No pending enrollment for this session, or it expired |
| `already_active` | 409 | The relay ID is already enrolled and not revoked |
| `too_large` | 413 | Body over its limit |
| `digest_mismatch` | 400 | The backup's `Content-Digest` does not match its bytes |
| `identity_mismatch` | 422 | The backup names another relay |
| `rate_limited` | 429 | Too many requests; see `Retry-After` |
| `unavailable` | 503 | Politburo is starting, fenced for recovery or cannot store; see `Retry-After` |

## Routes

| Route | Secret | Body | Success |
|---|---|---|---|
| `POST /device/v1/enrollments` | none, window open | `EnrollmentRequest` | 202 `EnrollmentReply`, pending |
| `GET /device/v1/enrollments/current` | session | none | 200 `EnrollmentReply` |
| `POST /device/v1/enrollments/current/collect` | session | none | 200 `Credentials` when approved, else 202 `EnrollmentReply` |
| `POST /device/v1/enrollments/current/confirm` | device token | none | 204 |
| `POST /device/v1/displays/pending` | device token | `PairingRequest` | 200 `PairingReply` |
| `POST /device/v1/remotes` | device token | `RemoteList` | 200 `RemoteReply` |
| `POST /device/v1/remotes/enroll` | device token | `RemoteEnrollment` | 200 `RemoteReply` for that relay |
| `POST /device/v1/remotes/displays/pending` | device token | `RemotePairing` | 200 `PairingReply` |
| `PUT /device/v1/remotes/{relay}/backup` | device token | archive bytes | 201 stored, 200 identical to the latest |
| `PUT /device/v1/backup` | device token | archive bytes | 201 stored, 200 identical to the latest |
| `GET /device/v1/firmware/{sha256}` | device or download token | none | 200 package bytes |
| `POST /device/v1/revisions` | device token | `RevisionCheck` | 200 `RevisionReply` |

Only `POST /device/v1/enrollments` depends on the despot's 15-minute window. The other routes keep working while it
is closed.

## Enrollment

1. The relay generates the six-digit code and a session secret and shows the code on its page. It sends its ID,
   model, firmware, capabilities (including `managed-v1`), the code, the session secret and its current local values
   for import: display names, Wi-Fi profiles, admin token hashes, time zone, hostname, NTP server and OLED timeout.
   A bridge adds `remotes`: the [link and details](#remote-relays) of every relay it serves over LoRa, without the
   details while it has not heard from one since its start. A Politburo from before 2.1.0 answers `invalid` to that;
   the relay then asks again without them.
2. Politburo keeps one pending request per relay ID. A repeat with the same session secret gets the same reply. A
   request with a new session secret replaces the pending one, with its new code. A relay ID that is already active
   gets `already_active`; a relay replaced from its archive never enrolls again.
3. While its page shows the code, the relay polls `GET …/current` every 5 s, for at most 15 minutes.
4. After the despot approves, the relay calls `collect`. Repeated collects return the same credentials until the
   relay confirms. The relay stores them as candidates, connects to MQTT with them and then calls `confirm` with the
   new device token. Confirm ends the session secret, and the relay commits managed mode and its certificate pin.
5. Credentials not confirmed within 15 minutes of approval expire: the broker and the device listener deny them,
   and the relay stays in its previous mode. A rejected or expired request leaves the relay standalone.

```json
{"relay":"0a1b2c3d4e5f","model":"Wio-LR2021","firmware":"1.3.0","capabilities":["managed-v1"],"code":"482915","session":"X2ZtdHuCiZCXnqWss7rByM_W3eTr8vkABw4VHCMqMTg","import":{"displays":[{"display":"1a2b3c4d5e6f","name":"lobby","model":"E1002","firmware":"1.2.0"}],"wifi":[{"ssid":"Example-Infra","password":"correct-horse-42"}],"time_zone":"EET-2EEST,M3.5.0/3,M10.5.0/4"}}
```

```json
{"state":"pending","expires_ms":1797725700000}
```

`Credentials` carry the device token and the broker access. The MQTT client ID and, in the pilot, the username are
the relay ID. `ca` is the PEM trust for the broker's chain.

```json
{"relay":"0a1b2c3d4e5f","device_token":"vsXM09rh6O_2_QQLEhkgJy41PENKUVhfZm10e4KJkJc","mqtt":{"uri":"mqtts://mqtt.example.net:62483","client_id":"0a1b2c3d4e5f","username":"0a1b2c3d4e5f","password":"-gEIDxYdJCsyOUBHTlVcY2pxeH-GjZSboqmwt77FzNM","root":"hopaganda/v1","ca":"-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----\n"}}
```

## Display pairings

A managed relay submits each newly paired display and re-submits pending ones after reconnecting. Each new
association has a `bond` mark generated by the relay, encoded as 16 lowercase hex digits. The mark identifies
the association independently of its BLE address and contains no key material. A repeat for the same display and
bond updates a pending entry's details. A changed bond on an approved display withdraws the old approval.
The relay acts on the retained `relay/R/displays` list. Pending displays receive no content or settings, and
the relay removes a rejected association when the display checks in again.

```json
{"display":"1a2b3c4d5e70","bond":"91307c2b21b3a5db","model":"E1002","firmware":"1.2.0","name":"cafe"}
```

A display that enrolled in a window opened by a Politburo `pair` command carries that command's request. Politburo
approves it at once when the request is its own, still open and for this relay, so pairing from Politburo needs no
second step. Any other request number leaves the entry pending. A relay that restarts before submitting loses the
link, and the entry waits for approval as one paired locally does.

```json
{"display":"1a2b3c4d5e70","bond":"91307c2b21b3a5db","model":"E1002","firmware":"1.2.0","name":"cafe","request":17}
```

```json
{"state":"approved"}
```

## Remote relays

A relay without a network of its own is reached over LoRa through an enrolled one, its bridge.
[What that means for the relay](enrollment.md#remote-relays-over-lora). The bridge speaks for it here, with its own
device token; the remote relay gets no credentials.

After each broker connection, whenever its pairings change, and once in a while besides, the bridge sends the complete
list of its remote relays, at most 8. `pairing` tells one pairing of two relays from the next: the first 8 bytes of an
HMAC-SHA-256 of `mark` under their shared key.

```json
{"remotes":[{"relay":"0a1b2c3d4e60","pairing":"5c0f1e2d3b4a6978"}]}
```

```json
{"remotes":[{"relay":"0a1b2c3d4e60","state":"unknown"}]}
```

| State | Meaning | The bridge |
|---|---|---|
| `unknown` | Not enrolled | Asks the relay for its details and sends them to `remotes/enroll` |
| `enrolled` | Enrolled through this bridge | Carries its [topics](mqtt.md#remote-relays) and submits its displays |
| `removed` | The despot revoked it | Tells the relay, which keeps its content and stays locked. Restoring the identity requires direct enrollment and operator approval |
| `elsewhere` | Enrolled by itself, or through another bridge that still has it paired | Leaves it alone |

A bridge that is enrolled vouches for its remote relays, so `remotes/enroll` needs neither the window nor the despot
for a previously unknown relay. Politburo allows eight unrevoked enrollments per bridge, including unlisted relays.
At capacity, a new enrollment returns 429. Revoking a remote relay frees its slot.
The details carry the relay's local values for import. They never carry Wi-Fi profiles: those stay on the relay, and
its config says `"wifi_local":true`. The reply is the relay's state, `enrolled` when all went well; a repeat changes
nothing.

```json
{"link":{"relay":"0a1b2c3d4e60","pairing":"5c0f1e2d3b4a6978"},"details":{"model":"Wio-LR2021","firmware":"2.0.0","build":"6aaba3ab","import":{"displays":[{"display":"1a2b3c4d5e71","name":"pier","model":"E1002","firmware":"1.5.2"}],"wifi":[],"time_zone":"EET-2EEST,M3.5.0/3,M10.5.0/4","hostname":"relay-pier"}}}
```

The bridge submits the remote relay's displays as that relay would its own.

```json
{"relay":"0a1b2c3d4e60","pairing":{"display":"1a2b3c4d5e71","model":"E1002","firmware":"1.5.2","name":"pier"}}
```

A Politburo from before these routes answers `not_found` to the list. The bridge then passes its own content on to its
remote relays, as it does while standalone. `not_found` to the other routes means that the relay is not, or no
longer, this bridge's; it sends the list again.

The remote relay's [backup](#backup-upload) comes over LoRa in parts, once it has not changed for 15 minutes. The bridge
puts it together, checks its digest and uploads it under that relay's ID, whose `state.device` it must have. The remote
relay learns the outcome and does not send an archive again that was stored or refused.

**Update the bridge first.** From 2.0.0 on, a bridge works with remote relays of its own and every earlier version, and
not with later ones. Politburo leaves `relay_firmware` out of a remote relay's config while that image is newer than the
firmware its bridge runs, and adds it once the bridge reports the update.

## Backup upload

The relay uploads its full archive after confirming enrollment and after durable changes to restorable
configuration or BLE bonds, debounced by 60 s. It skips an archive whose digest matches the last acknowledged one
and retries the newest after a failure, also after a reboot. The request carries
`Content-Digest: sha-256=:<base64>:` ([RFC 9530](https://www.rfc-editor.org/rfc/rfc9530.html)). Politburo checks
the size and digest, parses the archive as JSON and requires its `state.device` to equal the authenticated relay ID.
It acknowledges only after the bytes are durably stored, and keeps the archive otherwise opaque.

## Firmware packages

Politburo stores firmware files and names, in each relay's
[`relay/R/config`](mqtt.md#relay-settings-and-display-records), the display package the relay offers (`HGFW`, from
the display repository's `make_ota_image`, at most 5 MiB less 4 KiB) and the relay application image it should run (the ESP-IDF
app image, at most one 5 MiB OTA slot). The relay fetches both over this listener, with its pinned certificate and
device token, from `GET /device/v1/firmware/{sha256}`, the digest in 64 lowercase hex digits, as
`application/octet-stream`. The route serves only files named in that relay's current or previous config; others
are `not_found`. A [remote relay](mqtt.md#remote-relays) has no device token. It uses the `token` in its config's
`downloads`, over whatever Wi-Fi it finds, with the address and the certificate pin from its bridge. A file never changes under its digest, so the relay may resume with a `Range` request and
Politburo may answer 206. The relay discards a file whose size or SHA-256 differs from the config, and reports it
as `invalid` in `relay/R/status`. It keeps the display package in flash, so displays can still get it after a restart
without the network. A relay whose partition table is from before 2.0.0 has no place for one: it reports `no_room` and
fetches nothing until it has been flashed over USB once.

The relay streams its own image into the inactive OTA slot, checking the digest as it writes, and refuses an image
whose descriptor names another project or chip. It installs the named image whenever its digest differs from the
last image it installed this way, whatever the version, so Politburo can also roll back. It restarts into it when
no display firmware transfer or BLE check-in is active. An image that fails to confirm itself after the restart is
rolled back by the bootloader and reported as `rolled_back`; the relay does not try that digest again. Local OTA
by URL remains only in the recovery AP, for repair.

## Revision check

After confirming enrollment and after a local archive restore, the relay sends the central revisions it has
accepted. Politburo compares each with the last revision it issued on that stream. If the relay is ahead on any
stream, Politburo answers `fenced`, stops publishing to that relay and alerts the despot; the relay keeps serving its
cached state and repeats the check hourly. Otherwise it answers `current`. Revisions are issued as
`max(now in Unix ms, last + 1)` (`state::next_revision`), so a database restored from an older snapshot normally
answers `current`.

```json
{"content":1797724700000,"settings":1797724800000,"displays":null}
```

```json
{"state":"current","server_ms":1797724900000}
```

## Limits

| Item | Limit |
|---|---|
| JSON body | 16 KiB; enrollment request 128 KiB |
| Backup archive | 256 KiB |
| Secret | 43 base64url characters |
| Confirmation code | 6 digits |
| Relay Wi-Fi profiles | 3, unique SSIDs; PEM CA up to 8 KiB each |
| Displays imported or approved | 64 per relay |
| Remote relays | 8 per bridge |
| Model, firmware, build | 16, 32, 32 bytes |
| Display package, relay image | 5 MiB less 4 KiB, 5 MiB |
| Enrollment window, pending request, unconfirmed credentials | 15 minutes each |
