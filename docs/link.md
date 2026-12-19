# BLE link between display and relay

**Development draft, link version 1.** Implemented by [`src/link.rs`](../src/link.rs) with the vectors in
[`tests/link.rs`](../tests/link.rs). Covers binding, the check-in greeting and full frame transfer.

## Roles and GATT

The relay is the BLE peripheral and GATT server and advertises continuously. A display wakes, scans as central, connects,
encrypts and disconnects again before any long panel refresh.

| Item | Value |
|---|---|
| Primary service | `735b73de-276c-480c-b034-1d5372caf219` |
| Exchange characteristic | `9709b08c-00b3-4fb4-b79b-8535f8e50f85`, read and write, authenticated encryption required |
| Advertising | 128-bit service data under the service UUID: link version byte, flags byte |
| Flags | bit 0: enrollment window open |
| Scan response | Relay name, `hg-relay-` plus the last six ID digits |

One exchange is a write of a complete request followed by a read of its complete response, at most 512 bytes each
(long writes and reads where the ATT MTU is smaller). The relay keeps the latest response per connection and answers
a read without a preceding request with `Rejected(Malformed)`.

## Pairing and binding

LE Secure Connections only, with MITM protection and bonding. The display declares *DisplayOnly* and the relay
*KeyboardOnly*, which selects **passkey entry**: the display shows a six-digit code and the operator types it on the relay.

Numeric comparison does not fit an e-paper display. The Bluetooth Security Manager allows 30 seconds per pairing step, and
a full panel refresh takes about as long. So the display shows its code *before* pairing starts:

1. An unpaired display enters enrollment by a button press or genuine power-up. It starts BLE (so the random number
   generator is truly random), draws a fresh code with `esp_fill_random`, displays it and scans for enrolling relays
   for up to five minutes.
2. The operator opens the relay's enrollment window and types the code. Only then does the relay set the enrollment
   flag, for one display and at most five minutes.
3. The display connects to the enrolling relay with the strongest signal and pairs. The display supplies its code and the
   relay the typed one. A mismatch fails pairing on both ends. After three failures the display draws a new code and the
   relay closes its window, so a code cannot be found by retrying.
4. Over the encrypted link the display sends `Hello`. In standalone mode the typed code is the local approval: the relay
   stores the association and answers `Welcome { status: Enrolled }`, then closes the window. The display stores the
   relay ID and identity address.

Outside an open window the relay disconnects any peer it has no association for, so pairing cannot start. A display that
already has a relay does not enroll. Moving a display needs a physical reset first, which also deletes its bond. A reset
display that enrolls again with the same relay replaces its old association and bond, whatever address it now uses.
Only a new pairing inside the window counts as enrollment; encryption restored from an existing bond never does.

## Check-in

A bound display scans only for its relay's identity address, connects and encrypts with the stored bond. A link that is
not encrypted and authenticated is abandoned. The display sends `Hello` and reads the response:

| Response | Display action |
|---|---|
| `Welcome { Known }` | Normal check-in. Continue with `Sync`, below. |
| `Welcome { Removed }` | The relay operator removed the display. Forget the relay, the bond and the stored frame, and show the unpaired screen. |
| `Rejected(Unknown)` | The relay has a bond but no association. Keep pixels and association, report in diagnostics. |
| No relay, failed encryption | Keep everything and retry at the next interval. Never forget a relay on an unauthenticated signal. |

The relay identifies the display by its bonded identity address and checks that `Hello.display` matches the association
for that address, so one bonded display cannot speak for another. Removal marks the association; the relay answers
`Removed` at the next check-in, then deletes the bond and record. An operator can also force deletion of a display that
never returns.

`Welcome` carries the relay's calendar time when its clock is set, from NTP in standalone mode. A display without its
own network time adopts it from its bound relay only, after `Known` or `Enrolled`, when it has no calendar time or is
off by two seconds or more. The value is taken as the relay answers, so it runs behind by the read latency, typically
well under a second.

For a display that announces feature 32, local time, a relay with a time zone also sends its current offset from UTC
in minutes, daylight saving included. The display uses it to show local times, such as when its content last
changed. The offset is left out for other displays, whose decoders reject the extra bytes, and when the relay has no
time zone.

## Frame transfer

After `Welcome { Known }` the display sends `Sync`. The relay compares the frame it wants this display to hold with the
`stored` state from `Hello`, by fingerprint:

| Answer | Display action |
|---|---|
| `Current` | Nothing to fetch. Disconnect. |
| `Offer` with the stored fingerprint | Identical pixels at a new revision: adopt the revision, send `Stored`, no transfer and no refresh. |
| `Offer` with another fingerprint | Check format and size against the panel, then `Fetch` from offset 0, appending each `Chunk` until the offered byte count. |

Each `Fetch` names the offered revision and the next offset; each `Chunk` echoes the offset with at most 480 bytes. The
display verifies bounded decompression and the fingerprint, stores the frame durably and only then sends `Stored`,
which the relay answers with `Ack` and records as *transferred*. The display disconnects before the panel refresh and
reports the frame as `applied` in its next `Hello`. A relay whose offer changed meanwhile answers `Fetch` with
`Rejected(Stale)`; the display discards the partial stream and syncs at its next check-in. A broken link loses only the
partial stream: the stored frame stays valid.

In standalone mode every display inherits the relay's default content. The relay renders it for the display's profile
and offers the relay content revision, at least 1. Revisions are reported, never compared: the relay decides by
fingerprint, so a changed welcome text at the same revision still reaches the display.

## Display firmware

After a check-in that brought no new frame, a display may ask `Firmware`. The relay answers `Firmware` with the
version, length and package SHA-256 it offers for this display's model, or `Current` when it has nothing to offer. A
relay before this addition answers `Rejected(Malformed)`, which the display reads as no offer. The display takes only
a strictly newer `major.minor.patch` that has not failed a trial on it.

Every image carries a build identity: the ELF SHA-256 in its ESP-IDF application descriptor (image bytes 176–207),
which changes with every build whatever the version. A display reports its own in `Hello`, and a relay that sees it
answers with tag 7, which adds the package's build and a force flag. For development the operator can force an
update: the relay then offers the package to every display of the model whose build differs, and the display takes it
when its own build differs, whatever the versions, unless that package failed a trial on it. Once installed the builds
match and the offer stops, so a forced update cannot repeat. The relay sends tag 6, without a build, to displays that
do not report one; they ignore force.

The display then asks `FirmwareFetch` with the package
digest from offset 0, appending each `Chunk`. A relay that no longer holds that package answers `Rejected(Stale)`; the
display abandons the update and asks again at a later check-in. A cut transfer starts over.

The package is the [firmware package](#firmware-package), unpacked a block at a time into the update slot. The display
activates the image only when the package and image digests match and the image's application descriptor names the
offered version and, when the offer names one, the offered build. The new image confirms itself with a successful check-in after restart, without a panel refresh;
otherwise it rolls back and the display never takes that package again.

## Firmware package

A display image as a header and 64 KiB zlib blocks, so a display inflates one bounded block at a time. Little-endian,
built by `hopg-cli pack-firmware`, parsed by `hopaganda_proto::firmware::Header`.

| Field | Encoding |
|---|---|
| Magic | `48 47 46 57` (`HGFW`) |
| Format | byte, 1 |
| Model | byte count 1–16, UTF-8; the `Hello` model, such as `E1002` |
| Project | byte count 1–32, UTF-8; the ESP-IDF project name, `hopaganda-display` |
| Version | byte count 1–32, UTF-8; the application version |
| Image bytes | u32, 1–16 MiB |
| Image SHA-256 | 32 bytes |
| Block length | u32, 65536 |
| Block count | u32, image bytes divided by the block length, rounded up |
| Compressed lengths | one u32 per block, 1–131072 |
| Blocks | zlib streams in order; each inflates to a full block, the last to the rest of the image |

A package is at most 8 MiB. The link offers its SHA-256 as the package digest. Example: a 70,000-byte `E1002` image of
`hopaganda-display` 0.2.1 in blocks of 300 and 20 compressed bytes has the 87-byte header
`48 47 46 57 01 05 45 31 30 30 32 11 68 6f 70 61 67 61 6e 64 61 2d 64 69 73 70 6c 61 79 05 30 2e 32 2e 31 70 11 01 00`,
then the image digest, then `00 00 01 00 02 00 00 00 2c 01 00 00 14 00 00 00`.

## Messages

Postcard subset as in the [wire format](protocol.md): shortest varints, fixed-size byte arrays, options as 0 or 1 then
the value, strings as a byte count then UTF-8. Every message starts with the link version byte, then a tag.

| Request tag | Name | Fields in order |
|---|---|---|
| 0 | Hello | identity: display ID (6 bytes), model (string ≤ 16), firmware (string ≤ 32), build (option, 32 bytes); panel: width (u16), height (u16), format (byte, 1–3); features (u32 bit set); start reason (byte); power: battery millivolts (option u16), power state (option byte); relay signal (option i8 dBm, −127 to +20); stored frame (option), applied frame (option) |
| 1 | Sync | none |
| 2 | Fetch | revision (positive u64), offset (u32) |
| 3 | Stored | frame state |
| 4 | Firmware | none |
| 5 | FirmwareFetch | package digest (32 bytes), offset (u32) |

A frame state is a revision (positive u64) followed by the 32-byte SHA-256 fingerprint from the
[frame contract](rendering.md). Features: 1 battery, 2 buttons, 4 buzzer, 8 LED, 16 partial refresh, 32 local time
(accepts the UTC offset in `Welcome`). Start reasons:
0 power-up, 1 reset, 2 abnormal reset, 3 timer, 4 button, 5 maintenance (a check-in while the display's maintenance
mode runs). The relay signal is the RSSI the display measured on this
connection before sending `Hello`, a single two's-complement byte; the relay adds its own reading of the display, so
both directions of the link are known. The build is the running image's ELF SHA-256. Power states, from the display's
charger: 0 on battery, 1 charging, 2 charged (external power, battery full), 3 external power without charging (no
battery, a fault or a temperature limit). Every field is required; options are written as absent, never left out.

| Response tag | Name | Fields in order |
|---|---|---|
| 0 | Welcome | relay ID (6 bytes), status (0 enrolled, 1 known, 2 removed), relay time (option u64 ms since the Unix epoch), UTC offset (option i16 little-endian minutes, −1440 to 1440; only when set, and only to displays with feature 32) |
| 1 | Rejected | reason (0 malformed, 1 unsupported, 2 unknown display, 3 busy, 4 stale offer) |
| 2 | Offer | frame state, format (byte, 1–3), width (u16), height (u16), stream bytes (u32, 1–262144) |
| 3 | Current | none |
| 4 | Chunk | offset (u32), data (byte count 1–480, then bytes) |
| 5 | Ack | none |
| 6 | Firmware | version (string 1–32), package bytes (u32, 1–8388608), package digest (32 bytes) |
| 7 | Firmware with build | the tag 6 fields, then the image build (32 bytes) and force (byte, 0 or 1) |

Reject unknown versions, tags and enum values, overlong strings, zero revisions and trailing bytes.

## Known limits

- When a peer with a bonded address asks to pair again, `esp32-nimble` 0.14 deletes the stored bond before the
  pairing runs. Outside a window that pairing then fails, so a device that spoofs a display's public address can make the
  relay lose that display's bond. The display keeps its pixels and binding and reports failed encryption; the operator
  forgets and re-enrolls it. Resolvable private addresses on the display would close this, at the cost of IRK handling.
- One write and one read per chunk is simple but slow: about 2 kB/s measured for frames at the default connection
  interval. Before a firmware transfer the display asks for a 7.5–15 ms interval, the 2M PHY and long data packets:
  6.3 kB/s measured at close range. Measure at a sign's distance before adding notifications or larger writes.
- Check-in time, coexistence with relay Wi-Fi and the reach of 1M PHY are not measured yet.

## Vectors

Display `aabbccddeeff`, relay `001122334455`.

| Meaning | Hex bytes |
|---|---|
| Hello: E1002, firmware 0.1.0, no build, 800 × 480, six-colour, features 0x0f, timer, nothing else known | `01 00 aa bb cc dd ee ff 05 45 31 30 30 32 05 30 2e 31 2e 30 00 a0 06 e0 03 03 0f 03 00 00 00 00 00` |
| Same with build 32 × `5a`, button, 3700 mV, charging, relay at −61 dBm, stored and applied revision 4, fingerprint 32 × `11` | `… 30 2e 31 2e 30 01 5a…5a a0 06 e0 03 03 0f 04 01 f4 1c 01 01 01 c3 01 04 11…11 01 04 11…11` |
| Welcome, enrolled, relay clock unset | `01 00 00 11 22 33 44 55 00 00` |
| Welcome, known, relay time 1765000000123 ms | `01 00 00 11 22 33 44 55 01 01 fb e4 ca 91 af 33` |
| Welcome, removed, relay clock unset | `01 00 00 11 22 33 44 55 02 00` |
| Welcome, known, relay time 1765000000123 ms, UTC+2 h (120 minutes) | `01 00 00 11 22 33 44 55 01 01 fb e4 ca 91 af 33 01 78 00` |
| Welcome, known, relay clock unset, UTC−5 h (−300 minutes) | `01 00 00 11 22 33 44 55 01 00 01 d4 fe` |
| Rejected, unknown display | `01 01 02` |
| Sync | `01 01` |
| Fetch revision 4 from offset 480 | `01 02 04 e0 03` |
| Stored revision 4, fingerprint 32 × `11` | `01 03 04 11…11` |
| Offer revision 4, fingerprint 32 × `22`, six-colour 800 × 480, 30000 bytes | `01 02 04 22…22 03 a0 06 e0 03 b0 ea 01` |
| Current | `01 03` |
| Chunk at offset 480 with `de ad be ef` | `01 04 e0 03 04 de ad be ef` |
| Ack | `01 05` |
| Rejected, stale offer | `01 01 04` |
| Firmware | `01 04` |
| FirmwareFetch, digest 32 × `11`, offset 480 | `01 05 11…11 e0 03` |
| Firmware offer 0.2.1, 1299226 bytes, digest 32 × `aa` | `01 06 05 30 2e 32 2e 31 9a a6 4f aa…aa` |
| Same with build 32 × `5a`, forced | `01 07 05 30 2e 32 2e 31 9a a6 4f aa…aa 5a…5a 01` |
