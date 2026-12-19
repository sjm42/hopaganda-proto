# Display firmware through the relay

**Design 2026-12-18, released in 1.0.0 and tried on hardware since; see the results below.** Displays update their
firmware from their bound relay over the BLE link, without anyone visiting the sign. The maintenance HTTP update
stays as the service path. The wire messages and package format are in
[link v1](../docs/link.md#display-firmware).

## Starting point

- In maintenance a display can pull an image from an HTTP URL into its other 6 MiB slot, with rollback. That needs
  someone at the sign to start maintenance.
- The 0.2.0 display image is 2,061,840 bytes. Packed as 64 KiB zlib blocks it is 1,325,330 bytes (64 %).
- The BLE link moves one request and one response per 480-byte chunk. A measured visit moved a 5,210-byte frame in
  11 chunks and 2.8 s at the default connection interval: about 2 kB/s, so a package would take around 11 minutes.
  The display therefore asks for a fast link before a firmware transfer (see below). LoRa is out of the question.

## Choices

| Question | Choice | Why |
|---|---|---|
| How the image reaches the display | The relay holds it; displays pull it over BLE | Works wherever check-ins work, one download for every display, no Wi-Fi password on the signs |
| Where the relay keeps it | PSRAM, fetched again from a URL after every relay start | 8 MiB PSRAM is mostly idle and the relay rarely restarts. No partition change, no flash wear, no USB flash. |
| What the relay stores | The `HGFW` package exactly as displays consume it | The relay only verifies; it never compresses. The display inflates one 64 KiB block at a time. |
| Who gets it | Nobody until the administrator ticks *Update displays to this firmware* | No device action without explicit assignment |
| Which version a display takes | Only a strictly newer `major.minor.patch` than it runs | No accidental downgrades; a downgrade still works through maintenance HTTP |
| Development builds | *Force* installs any build that differs from the running one | No version bump per test build; the build identity stops repeats |

## Flow

1. `./make_ota_image` in the display repository writes `firmware-disp.bin` and, through
   `hopg-cli pack-firmware`, `firmware-disp.hgfw`. Serve the package over HTTP.
2. The relay's Displays tab takes the package URL and the *Update displays to this firmware* switch, stored in the
   relay settings.
3. Soon after Wi-Fi is up, and whenever the URL changes or *Fetch again* is pressed, the relay downloads the package
   (at most 8 MiB) into PSRAM. It checks the header, the project `hopaganda-display`, the length and computes the
   package SHA-256. A failed fetch is retried every ten minutes. The console and the Displays tab say what it holds.
   A new URL or *Fetch again* drops the held package first, so PSRAM never holds two, and running transfers are cut
   at their next chunk. Until the new package is in, nothing is offered; a failed fetch leaves none until a retry
   succeeds. The relay does not poll the URL: after replacing the file, press *Fetch again*.
4. A display that checked in and received no new frame asks `Firmware`. With the switch on, a matching model and a
   newer version, the relay offers version, length and digest. A display that reported its build in `Hello` also gets
   the package's build and the force flag (tag 7). With *Force* ticked as well, any display of the model whose build
   differs gets the offer.
5. The display decides. Newer, or forced with a build other than its own, and not refused before: it asks for a
   7.5–15 ms connection interval, the 2M PHY and long data packets, then fetches the package chunk by chunk.
6. Each completed zlib block is inflated to exactly its size and written to the update slot. The first block must
   carry the ESP-IDF application descriptor of `hopaganda-display` with the offered version and, when offered, build.
7. With every byte received, the package SHA-256 must match the offer and the image SHA-256 must match the header.
   Only then is the slot activated. The display records the trial in NVS and restarts.
8. The new image starts on trial. It does not redraw the panel and does not open maintenance: it checks in, up to
   three times. A check-in that reaches the relay with a working panel confirms the image; anything else marks it
   invalid, records the package digest as refused and reboots into the old image. A crash during the trial is caught
   by the bootloader rollback, and the old image then records the refusal itself.
9. The next `Hello` carries the new version and build. The relay marks the display updated and offers it nothing
   more.

When the link drops mid-transfer, the display reconnects in the same wake, greets the relay and resumes at the
next missing chunk. A relay answering `Busy` is asked again after 3 s. Both go on until `FIRMWARE_RESUME_S` (60 s)
pass without a new chunk, and the relay's slot (`FIRMWARE_TURN_S`, 90 s) still holds for it. A transfer that cannot
resume, or was cut by a relay restart, starts over at a later check-in. The relay console
logs the offer, progress every 10 % with the rate, and how the transfer ended; the Displays tab shows a progress bar
per display.

## Builds and forced updates

A build is the ELF SHA-256 that espflash writes into the image's application descriptor: every link gives a new one,
an unchanged rebuild the same. The display reports its own in `Hello`; the relay reads the package's from the first
block when it fetches it. Consoles and pages show the first eight hex digits, as the ESP-IDF boot log prints them.

*Force* is for development, so a test build needs no version bump. It cannot loop: once a display runs the build the
offer stops, and a forced image that fails its trial is refused like any other. Leave it off in normal use: with it
on, a display that rolled back to an older build gets offered the package again at every check-in, and declines it.

## Integrity

Nothing is written to flash before the first block passes its checks, and nothing is activated before all of them
pass. A failure anywhere ends the transfer, discards the partial image and leaves the running firmware in place.

| Check | Where | Catches |
|---|---|---|
| Project name `hopaganda-display` | `hopg-cli pack-firmware`, and the relay's header check | A relay image packed or fetched as display firmware |
| Package length against the header | Relay, on fetch | A truncated or padded download |
| BLE link encryption with message integrity | Both radios | Corrupted or injected packets on the air |
| Package digest in every `FirmwareFetch` | Relay, per chunk | Chunks of a package that changed mid-transfer (`Rejected(Stale)`) |
| zlib checksum and exact size per 64 KiB block | Display, per block | A corrupt or misplaced block |
| Application descriptor in the first block: project, the offered version and, when offered, build | Display, before the first flash write | The wrong program, version or build |
| Package SHA-256 against the offer | Display, after the last chunk | Any difference from the bytes the relay hashed |
| Image SHA-256 against the package header | Display, after the last block | Any difference from the image the packer hashed |
| ESP-IDF image verification | Display, when the update finishes | An image the bootloader would not start |
| Trial boot: a relay check-in with a working panel within three tries | Display, after the restart | An image that starts but does not work; it rolls back and that package is refused from then on |

The digest is the package's identity: a chunk request naming any digest but the held package's is refused as stale.
*Fetch again* drops the held package before downloading, so it cuts running transfers even when the file turns out
unchanged; the displays start over at a later check-in. The
plain HTTP update in maintenance checks the descriptor before writing and ESP-IDF's verification at the end; the
relay's own HTTP update does the same with project `hopaganda-relay`.

## Risks and limits

- **Authenticity.** A display accepts firmware from its bound relay over the encrypted, passkey-bonded link, and
  checks project, version and digests. A relay administrator can therefore update every display. Signed packages,
  with an offline key and the public key in the display, would close that; the package format has a version byte for
  it.
- **Speed.** Measured once at close range (2026-12-18, relay at −29 dBm): a 1.33 MB package in 213 s, 6.3 kB/s
  steady from the first 10 %, about three times the 2 kB/s of frames. A bulk mode (notifications on a second
  characteristic, acknowledgements per block) is still the next step if signs at a distance need it, and resume across
  wakes after that.
- **Power.** On battery a display does not ask for firmware below 3.70 V at rest, about 45 %: a transfer keeps the
  radio busy for minutes and a weak cell sags. External power, or no reading, does not hold it back.
- **Settings rollback.** A rollback after an update returns to older firmware that reads the same settings. Fields
  added by the new version are refused by older firmware, so a release that adds settings fields needs care.
- **One at a time.** The relay hands firmware to one display at a time. Another display asking meanwhile hears that
  nothing is on offer and asks again at its next check-in, so a rollout spreads across the check-in schedules. The
  slot frees at the last chunk, or 90 s after the last fetch of a stalled transfer, which then cannot resume beside
  a newer one (`Busy`). On the bench a display finished its update while a second display checked in and fetched
  content.

## Hardware results

2026-12-18, one relay and one E1002 on a bench, display in maintenance with its Wi-Fi on: a forced update from a 0.2.2
build to 1.0.0 moved 1,329,535 bytes in 2,770 chunks in 212.5 s (6.3 kB/s). Four seconds after the transfer the
display checked in running the new build (start `reset`), confirmed the image and fetched the current frame. Later
check-ins showed the new build, and the relay offered nothing more.

2026-12-19, one relay and two E1002s. A new package arriving mid-transfer cut the running transfer at 10 % (`stale:
package changed`, now `package replaced or refetched`); the display started the new package from zero at its next visit.
Two transfers then ran side by side, at 6.1–6.3 kB/s and 3.3 kB/s. At 70 % of the faster one the relay's BLE controller
asserted in ROM (`BLE assert rwble.c 513`, in the controller interrupt) and the interrupt watchdog restarted the relay.
Hence one transfer at a time. Alone, the second display still ran at 3.4 kB/s with the stronger signal (−45 dBm, against
6.1 kB/s at −60 dBm for the first); both were on the same Wi-Fi network, so the cause is open. The next transfer to the
first display was cut at 26 % by a lost link, which led to resuming within the wake.

## Hardware checks still open

- Transfer rate and reliability at the sign's distance, with relay Wi-Fi idle and busy, and from a display out of
  maintenance.
- Trial confirmation and refusal: a deliberately broken image (the display's `rollback` profile), and power loss
  during the transfer and during the trial.
- Two displays updating from the same relay.
