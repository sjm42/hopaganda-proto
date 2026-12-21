# Device HTTPS interface

**Draft contract for the managed pilot.** Relays call Politburo's device listener for enrollment, display pairing
approval, backup upload and the revision check. Content, settings and status travel over [MQTT](mqtt.md#managed-pilot).
Types and validation live in `hopaganda_proto::managed` (feature `json`); the vectors below are tested in
`tests/managed.rs`. All IDs, names and secrets shown are fictional.
[Enrollment](enrollment.md) · [Pilot decisions](https://github.com/sjm42/hopaganda-politburo/blob/master/docs/decisions.md)

## Transport

- HTTPS with TLS 1.3 only and HTTP/1.1, on the configured device port, for example 63749. Base path `/device/v1`.
  The relay pins the listener's certificate at enrollment and requires it afterwards.
- JSON bodies are UTF-8 `application/json`, at most 16 KiB. Unknown and duplicate fields are refused. The backup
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
| `PUT /device/v1/backup` | device token | archive bytes | 201 stored, 200 identical to the latest |
| `GET /device/v1/firmware/{sha256}` | device token | none | 200 package bytes |
| `POST /device/v1/revisions` | device token | `RevisionCheck` | 200 `RevisionReply` |

Only `POST /device/v1/enrollments` depends on the despot's 15-minute window. The other routes keep working while it
is closed.

## Enrollment

1. The relay generates the six-digit code and a session secret and shows the code on its page. It sends its ID,
   model, firmware, capabilities (including `managed-v1`), the code, the session secret and its current local values
   for import: display names, Wi-Fi profiles, admin token hashes, time zone, hostname, NTP server and OLED timeout.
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

A managed relay submits each newly paired display, and re-submits pending ones after reconnecting. The request is
keyed by display ID: a repeat updates the pending entry's model, firmware and name. The reply is pending, approved
or rejected, but the relay acts on the retained `relay/R/displays` list, not on the reply. A display awaiting
approval looks like a freshly paired display without content. When the despot rejects it, the relay removes the
pairing at the display's next check-in.

```json
{"display":"1a2b3c4d5e70","model":"E1002","firmware":"1.2.0","name":"cafe"}
```

A display that enrolled in a window opened by a Politburo `pair` command carries that command's request. Politburo
approves it at once when the request is its own, still open and for this relay, so pairing from Politburo needs no
second step. Any other request number leaves the entry pending. A relay that restarts before submitting loses the
link, and the entry waits for approval as one paired locally does.

```json
{"display":"1a2b3c4d5e70","model":"E1002","firmware":"1.2.0","name":"cafe","request":17}
```

```json
{"state":"approved"}
```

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
the display repository's `make_ota_image`, at most 8 MiB) and the relay application image it should run (the ESP-IDF
app image, at most one 6 MiB OTA slot). The relay fetches both over this listener, with its pinned certificate and
device token, from `GET /device/v1/firmware/{sha256}`, the digest in 64 lowercase hex digits, as
`application/octet-stream`. The route serves only files named in that relay's current or previous config; others
are `not_found`. A file never changes under its digest, so the relay may resume with a `Range` request and
Politburo may answer 206. The relay discards a file whose size or SHA-256 differs from the config, and reports it
as `invalid` in `relay/R/status`.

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
| JSON body | 16 KiB |
| Backup archive | 256 KiB |
| Secret | 43 base64url characters |
| Confirmation code | 6 digits |
| Relay Wi-Fi profiles | 3, unique SSIDs; PEM CA up to 8 KiB each |
| Displays imported or approved | 64 per relay |
| Model, firmware, build | 16, 32, 32 bytes |
| Display package, relay image | 8 MiB, 6 MiB |
| Enrollment window, pending request, unconfirmed credentials | 15 minutes each |
