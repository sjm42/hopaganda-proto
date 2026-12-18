# Display firmware through the relay

**Design and first implementation, 2026-12-18. Not yet tried on hardware.** Displays update their firmware from their
bound relay over the BLE link, without anyone visiting the sign. The maintenance HTTP update stays as the service
path. The wire messages and package format are in [link v1](../docs/link.md#display-firmware).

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
4. A display that checked in and received no new frame asks `Firmware`. With the switch on, a matching model and a
   newer version, the relay offers version, length and digest. A display that reported its build in `Hello` also gets
   the package's build and the force flag (tag 7). With *Force* ticked as well, any display of the model whose build
   differs gets the offer.
5. The display decides. Newer, or forced with a build other than its own, and not refused before: it asks for a 7.5–15 ms connection interval, the 2M PHY and
   long data packets, then fetches the package chunk by chunk.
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

A transfer cut by distance, a relay restart or a display timeout starts over at a later check-in. The relay console
logs the offer, progress every 10 % with the rate, and how the transfer ended; the Displays tab shows a progress bar
per display.

## Builds and forced updates

A build is the ELF SHA-256 that espflash writes into the image's application descriptor: every link gives a new one,
an unchanged rebuild the same. The display reports its own in `Hello`; the relay reads the package's from the first
block when it fetches it. Consoles and pages show the first eight hex digits, as the ESP-IDF boot log prints them.

*Force* is for development, so a test build needs no version bump. It cannot loop: once a display runs the build the
offer stops, and a forced image that fails its trial is refused like any other. Leave it off in normal use: with it
on, a display that rolled back to an older build gets offered the package again at every check-in, and declines it.

## Risks and limits

- **Authenticity.** A display accepts firmware from its bound relay over the encrypted, passkey-bonded link, and
  checks project, version and digests. A relay administrator can therefore update every display. Signed packages,
  with an offline key and the public key in the display, would close that; the package format has a version byte for
  it.
- **Speed.** Measured once at close range (2026-12-18, relay at −29 dBm): a 1.33 MB package in 213 s, 6.3 kB/s
  steady from the first 10 %, about three times the 2 kB/s of frames. A bulk mode (notifications on a second
  characteristic, acknowledgements per block) is still the next step if signs at a distance need it, and resume across
  visits after that.
- **Power.** Battery displays update like USB displays for now; a battery threshold waits for battery measurement.
- **Settings rollback.** A rollback after an update returns to older firmware that reads the same settings. Fields
  added by the new version are refused by older firmware, so a release that adds settings fields needs care.
- **One at a time.** The relay serves one BLE link at a time, so a rollout spreads across the displays' check-in
  schedules.

## Hardware results

2026-12-18, one relay and one E1002 on a bench, display in maintenance with its Wi-Fi on: a forced update from a 0.2.2
build to 1.0.0 moved 1,329,535 bytes in 2,770 chunks in 212.5 s (6.3 kB/s). Four seconds after the transfer the
display checked in running the new build (start `reset`), confirmed the image and fetched the current frame. Later
check-ins showed the new build, and the relay offered nothing more.

## Hardware checks still open

- Transfer rate and reliability at the sign's distance, with relay Wi-Fi idle and busy, and from a display out of
  maintenance.
- Trial confirmation and refusal: a deliberately broken image (the display's `rollback` profile), and power loss
  during the transfer and during the trial.
- Two displays updating from the same relay.
