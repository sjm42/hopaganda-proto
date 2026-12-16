# Independent design review, 2026-12-16

Milestone item: *Independently review the cross-repository design, privacy boundaries and proposed byte
assignments* ([milestones](milestones.md), line 7). This was a read-only review following [review.md](review.md),
with the privacy parts of [review-security.md](review-security.md). Apart from adding this file, nothing was edited
or committed, and no hardware was touched.

## Revisions reviewed

| Repository | Commit | Working tree |
|---|---|---|
| hopaganda-proto | `957ffc7c1657` (HEAD; the recorded checkpoint is `8edf222`) | clean |
| hopaganda-relay | `3c428eef6883` | clean (`notes/` planning files are git-ignored) |
| hopaganda-render | `b7d3b4299cba` | clean |
| hopaganda-display | `9b9539487f16` | clean |
| hopaganda-politburo | `89089bddf4d6` | clean |

Documents read in full were proto `README.md` and all of `docs/` and `development/`, relay `docs/api.md` and
`AGENTS.md`, render `docs/rendering.md`, all of display `docs/`, and all of politburo `docs/`. I also read the
proto `src/` to check that the implemented subset matches the text. That was a consistency check, not a code review.

## Summary

The design hangs together well. Its ownership boundaries are clear. "Accepted", "transferred" and "applied" are kept
apart throughout, and the docs are consistently careful about the evidence each claim needs. I checked all six
reference vectors by hand against the stated Postcard rules and they are correct. I found no critical issues.

One high finding affects the 0.1.0 invariant that a retained replay after a REST edit must preserve the edit. MQTT
session handling is left unspecified, and one plausible configuration breaks that invariant. Two medium findings
should be settled before v1 is declared a wire ABI: revision baselines when authority changes, and canonical varints
versus stock Postcard decoders. A third medium finding is a cross-document error in the broker ACL guidance.

## Findings

### H1 · High · The MQTT session mode and the live/retained classification are unspecified

- **Where:** `docs/mqtt.md:39-43` (retained replay rule and its test), `docs/mqtt.md:49` (connection lifecycle),
  `src/state.rs:40-46` (`Delivery::Live` / `Retained`).
- **Trigger:** The relay connects with CleanSession=0 (a persistent session). It accepts live QoS 1 message A on
  `relay/R/set/text` and persists it, then loses power before the PUBACK. After reboot an operator makes REST edit B
  while MQTT is still in backoff. When MQTT reconnects, the broker redelivers A from the session with DUP=1 and
  RETAIN=0. By MQTT 3.1.1 §3.3.1.3, RETAIN is 0 for an established subscription.
- **Impact:** A is classified as `Live`. Under rule 3 ("a deliberate repeat after an intervening edit") it replaces
  B, and the operator's edit is silently reverted. The documented test ("retain A, accept B through REST, reboot and
  redeliver A") only exercises the clean-session path, so it would pass anyway.
- **Expected:** One deterministic rule for which deliveries count as retained replays.
- **Suggested correction:** In the connection lifecycle, require CleanSession=1 for relays and state that the
  classification is the RETAIN flag of the received PUBLISH. With a clean session, unacknowledged QoS 1 state is
  discarded, and the retained copy comes back with RETAIN=1, where the fingerprint check catches it. If persistent
  sessions are ever wanted, the spec must say how a session redelivery is told apart from a deliberate repeat. DUP
  alone is not sufficient.
- **Regression check:** Run the documented A/B test twice, once with a clean session and once with the session
  redelivery sequence above. B must survive in both.

### M1 · Medium · Revision baselines across authority changes are undefined

- **Where:** `docs/protocol.md:50` ("strictly increasing for the target under its authority"), `docs/protocol.md:123`
  ("Ignore lower managed revisions"), `docs/enrollment.md:24-25`, `docs/security.md:40`,
  politburo `docs/service.md:36`, `src/state.rs:19-28`.
- **Trigger:** A standalone relay holds its default at local revision 7 and is then enrolled. Politburo's first
  publication for that default has revision 1. The same thing happens when Politburo's database is restored to an
  earlier point.
- **Impact:** If the relay compares against its current record, which is what `state::managed` does, it ignores the
  managed content until Politburo's counter passes 7. Politburo never sees an acceptance for it. The docs say to
  "reconcile revisions" after a rollback, but no wire or local mechanism carries that. The content record has no
  authority or epoch field, and the Management category is reserved.
- **Expected:** The point at which the relay's revision high-water mark resets is defined for each case:
  standalone→managed, re-enrollment, a different authority, and authority rollback.
- **Suggested correction:** Decide before freezing v1. One option is local and needs no wire change: committing a
  new authority, or an authorized rollback recovery, clears the per-target revision state and the per-topic
  fingerprints. The other is an epoch or authority generation that the relay can compare. Also state explicitly
  that the relay keeps the revision high-water mark after `RemoveOverride` and after display removal. Otherwise a
  stale lower-revision `Set` can bring old content back.
- **Regression check:** Use a state-module fixture with a standalone record at revision 7, then commit an authority
  change and apply a managed revision 1 → `Replace`. Separately, use a removed override followed by a redelivered
  older `Set` → `Ignore`.

### M2 · Medium · The broker ACL guidance blocks topics the relay must publish

- **Where:** politburo `docs/deployment.md:22` ("Limit publishes to the relay's own availability, progress and
  telemetry routes"), compared with proto `docs/mqtt.md:18-22`.
- **Impact:** A broker configured as written denies `relay/R/status`, `relay/R/reported` and `display/D/reported`.
  The authority would then never receive default acceptances or applied reports.
- **Suggested correction:** Point to the topic matrix instead of restating it, or list every relay-published row:
  availability, status, telemetry and reported for the relay, and reported, progress and telemetry for each
  assigned display.
- **Regression check:** The commissioning check at `deployment.md:31` should publish to every topic in the relay's
  scope, as well as trying to publish outside it.

### M3 · Medium · Canonical varints are stricter than "Postcard's wire specification" (uncertain)

- **Where:** `docs/protocol.md:13` ("shortest varints … reject overlong"), `docs/protocol.md:26` ("Use Postcard's wire
  specification"), `docs/protocol.md:15` (byte-for-byte comparison at equal managed revisions).
- **Trigger:** Another consumer, for example a future Politburo or a CLI using `serde` + `postcard`, decodes `80 00`
  as revision 0, or decodes an overlong encoding of a valid value. I believe the reference `postcard` decoder accepts
  non-shortest varints and only checks overflow in the final byte. I could not check this against its source here.
- **Impact:** Two consumers interpret the same bytes differently: one accepts them, one rejects them. A record that
  a serde-based Politburo accepts as valid could be rejected by the relay. Equal-revision byte comparison also
  depends on every encoder being canonical.
- **Suggested correction:** State that v1 is a *canonical subset* of Postcard. Decoders must reject non-shortest
  encodings, and a stock serde/postcard decoder is not a conforming validator on its own. Alternatively, have every
  consumer depend on this crate's codec.
- **Regression check:** Add a negative vector for an overlong revision (`… 81 00 …`) to the published table, not
  only to the tests, so that other implementations run it too.

### L1 · Low · The standalone JSON status and telemetry schema is undefined

- **Where:** `docs/mqtt.md:18-19, 27`, `docs/protocol.md:77`, `development/milestones.md:30`.
- **Impact:** 0.1.0 requires `hopg-cli` to observe availability and telemetry, but standalone status is "JSON" with
  no fields given. It is also unclear when the Postcard Heartbeat category is used: is it managed only? The relay and
  the CLI may diverge.
- **Suggested correction:** Add a minimal JSON status and telemetry example with units, or state that 0.1.0 uses
  the Postcard Heartbeat on `status`.

### L2 · Low · The recorded checkpoint predates normative changes

- **Where:** `development/milestones.md:11-12` names `8edf222`. Commit `957ffc7` then changed `docs/protocol.md`,
  including the normative JSON rule at line 98 (reject duplicate and unknown fields).
- **Suggested correction:** Record the commit that contains the text the implementation follows, or state that the
  checkpoint covers the wire bytes only.

### L3 · Low · Visitor data in events and diagnostics is handled inconsistently

- **Where:** `docs/security.md:20, 23` (sanitize visitor data in public or sanitized reports) compared with relay
  `docs/api.md:11, 27, 52`. The diagnostic export there excludes only keys and infrastructure credentials, and the
  required privilege for `GET /events` and `GET /content` is not stated.
- **Impact:** A downloadable "sanitized" support report could include the guest password. The impact is limited
  because that password is shown publicly anyway, but the two documents disagree on the rule.
- **Suggested correction:** Choose one rule and state which privilege tier from `api.md:52` each read route needs.

### L4 · Low · Fingerprint storage is unbounded if raw bytes are chosen

- **Where:** `docs/mqtt.md:39` (raw bytes *or* digest), `docs/architecture.md:38` (up to 64 displays), and
  `src/state.rs` `Source::fingerprint: &[u8]`.
- **Impact:** In the worst case raw payloads take about 65 targets × 3 suffixes × 4 KiB ≈ 780 KiB of persistent
  storage.
- **Suggested correction:** Require a fixed digest such as SHA-256 on the relay. Keep raw bytes as a host or test
  option only.

### L5 · Low · Relay-default reports can only say "accepted"

- **Where:** `docs/protocol.md:79`, `src/wire.rs` `validate_report`.
- **Question:** In managed mode, how does the relay tell the authority that a default was rejected with a trustworthy
  revision, or is pending a template? If this is intentional, say so next to the rule.

### L6 · Low · Reference vector coverage

- **Where:** `docs/protocol.md:87-94`.
- **Gap:** None of the vectors has `issued_at` present, a display-targeted `Set`, a string length of 128 bytes or
  more, or a display report. These are the fixtures that independent implementations will copy.
- **Suggested correction:** Add one or two positive vectors, plus the negative vector from M3.

## Optional suggestions

- In full-record JSON, values of `revision` and `issued_at` above 2^53 lose precision in browser JavaScript. Bound
  them or document the behavior.
- Proposed template 3 (Wifi): give byte limits for SSID (≤ 32 bytes) and passphrase (8–63 characters or 64 hex), so
  Politburo and the relay validate the same way. Proposed template 5 (Information): make the 64-pair bound a wire
  rule rather than an editor default.

## End-to-end walks

- **Success:** REST `PUT /content` → relay adapter → `state::standalone` (`Replace`) → assign local revision →
  persist the record and source bookkeeping → 200 with `revision` → retained Postcard Report on `relay/R/reported`
  with the local revision → OLED preview. The docs agree at every step.
- **Failure:** Covered by H1 (power loss with a QoS 1 message in flight) and by a failed flash write. For the flash
  write, `protocol.md:126`, `api.md:44` and the milestone note all require keeping the prior state and returning an
  error, and they agree with each other.

## Checked and consistent

- All six hex vectors decode by hand to the stated meanings: varints, ZigZag-free `i8` RSSI (`c9` = −55), and UTF-8
  `Å` = `c3 85`.
- Frame sizes for formats 1, 2 and 3 at 800 × 480, the `12` packing example, and the LoRa arithmetic (253 − 160 = 93).
- Lower-case 12-digit ID spelling is consistent across the docs and `DeviceId::from_str`.
- Planning conversations are git-ignored in the relay repository, as `collaboration.md` requires.

## Not verified

- `cargo test` was not run. The offline build failed because the crate `itoa` is not in the local registry cache.
- The reference `postcard` varint behavior (M3) was not checked against its source.
- I did not see the independent Python encoder mentioned in the milestone note.
- Relay `notes/` was not reviewed, nor the embedded, BLE and crypto details beyond the privacy boundaries. I did no
  rendering review beyond checking the arithmetic of the proposed format bytes.

## Is the task itself clear?

The intent is clear, but the scope and exit criteria are under-specified. An independent reviewer would need to
make these decisions on their own:

1. **Which revision.** The task names no commit. The milestone note records `8edf222`, but HEAD has moved past it
   (L2), and no sibling commits are listed, although `collaboration.md` asks for them.
2. **What "cross-repository design" covers.** It is not said whether the review includes relay `notes/`, proto
   `src/` and tests, or only `docs/`. I chose `docs/` in all five repositories, plus `src/` as a cross-check.
3. **"Privacy boundaries" is not a term defined anywhere.** The closest is the data-surface table in `security.md`.
   Naming that table, or listing the boundaries (public status, logs, diagnostics, reports, backups, retained
   topics), would remove the guesswork.
4. **"Proposed byte assignments" is ambiguous now that some bytes are implemented.** It is unclear whether the scope
   is only the implemented subset, or also the reserved categories, templates 2–5 and the frame format IDs in
   `rendering.md`.
5. **Where the output goes.** The General review prompt in `collaboration.md` says to report in chat only. This item
   gives no output location, so this file was written on explicit request.
6. **When the box can be ticked.** There is no acceptance rule, such as no open critical or high findings, or the
   protocol owner having answered each finding. It also says nothing on whether a finding may reopen the checkpoint.
7. **Ordering.** The item is listed before two items that are already checked. As a result the review is a
   post-implementation audit rather than the gate described in `collaboration.md` step 2. That is workable, but it
   should say so.

A suggested rewrite: *Independently review proto `<commit>` and sibling `<commits>`, covering all `docs/`, against
review.md and the security supplement's data-surface rules. Cover the assigned v1 subset and the proposed template
and frame-format bytes. Write findings to `development/design-review-<date>.md`. Tick the item when the protocol owner
has answered every finding and no critical or high finding remains open.*
