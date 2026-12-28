# Working across five checkouts

Use a common parent with `hopaganda-proto`, `hopaganda-relay`, `hopaganda-render`, `hopaganda-display` and `hopaganda-politburo` side by side. Keep portable work on stable Rust and ESP-specific tooling in firmware checkouts. Use local path dependencies initially. Record exact sibling commits at handover. Pin coordinated releases when distributions need reproducibility.

## Firmware requirements

- Write the entire Hopaganda firmware application in Rust, including startup, board drivers and hardware adapters.
  Do not write, generate or add C or C++ source, headers, shims or custom native ESP-IDF components.
- Define a Rust `fn main()` for each firmware binary and build it with Cargo. For ESP-IDF builds, use `esp-idf-sys` with
  `binstart` and use `embuild` in `build.rs` to propagate the SDK configuration and linker arguments. Use the standard
  SDK and bootloader through this build flow.
- Prefer the high-level `esp-idf-svc` and HAL APIs. Use Rust SDK bindings when those APIs lack an operation. Keep
  ESP-IDF dependencies in the firmware crates.

## Two-terminal workflow

1. Start the coordinator in the protocol checkout. Give the documentation pass one writer across all five checkouts. Read each repository's `AGENTS.md` explicitly when crossing boundaries. The root `CLAUDE.md` files import that same file. Do not fork the rules.
2. Start a fresh independent review session in the same checkout with read-only instructions. Resolve substantive questions before implementing the portable protocol. Review [milestones](milestones.md) and agree on a protocol commit.
3. For parallel development, start one writer in the relay checkout and another in the renderer checkout. Both read the protocol at the agreed checkpoint. Each session writes only inside its assignment. Next pair relay BLE with display firmware. Later pair the backend with independent client-side checks. These are responsibilities, independent of tool choice.
4. Use ordinary CLI sessions from the assigned repository, for example `codex` and `claude --model opus --effort high`. For a general Codex read-only pass use `codex --sandbox read-only`. For Claude planning use `claude --permission-mode plan` with explicit review-only scope. Give additional write access only for the repositories in a coordinated change. No automatic inter-agent messaging is required.
5. The operator relays short requests between terminals. Use one writer per repo. Avoid rebuilding against changing path dependencies. Pause at a stable commit during an interface change and rerun downstream checks afterward.
6. Cross-review stable commits. The implementation owner verifies each finding and fixes or explains it. Do not accept changes simply because a reviewer suggested them.

## Change and Git discipline

The protocol owner coordinates changes to serialized data, topic conventions and shared interfaces. Describe the affected consumer and a concrete failing example. Continue independent work. The owner checks existing facilities, compatibility and size, updates the canonical contract, definitions, fixtures and tests together when implementation is authorized, and returns a commit plus migration notes. Notify affected consumers before a breaking change. Escalate material product, security or hardware decisions to the operator.

Inspect status before edits. Preserve others' work. Stage only intentional paths and review the staged diff for private files. Local commits may follow verification in an authorized implementation task. Never push, tag releases or rewrite history without explicit direction. Do not commit installation information, original planning conversations, logs, live exports, captures, signing material or company branding. Use fictional examples. Keep small experiments isolated, record useful results and remove throwaways.

## Versions

Each component has its own version. If nothing but its dependencies changed, raise the patch number (0.0.1), not the
minor one (0.1.0): 2.5.0 becomes 2.5.1. That includes a new version of a sibling repository. Add a "Dependency updates."
entry to its `CHANGELOG.md`. Bump versions only when the operator asks for it.

## Copyable prompts

### Familiarize

> Read the local AGENTS.md, README and the relevant shared specifications in the sibling protocol checkout. Inspect current Git status and dependencies. Summarize the milestone, ownership boundaries and unresolved evidence. Do not edit anything.

### Start a milestone

> Implement only the agreed milestone item named in my message. Read the shared milestones and local instructions. Work within this repository. Preserve unrelated changes. Verify locally and give me hardware test steps. Coordinate any shared interface changes before editing another repository.

### Request a protocol change

> I own [component] at [commit] against protocol [commit]. [Example] cannot be represented because [reason]. Please assess [minimal change], compatibility and vector impact. Return the agreed decision, commit, tests and required consumer changes. I will continue [independent work].

### General review

> Follow hopaganda-proto/development/review.md. Review [repository and revision range] independently against the milestone. Report findings in chat only. Do not edit files, commit or access hardware.

### Embedded review

> Apply the general and review-embedded.md checklists to [target and revision]. Trace a cold boot, network outage, flash failure and OTA rollback. Distinguish source evidence from behaviour needing a device. Report only.

### Security review

> Read security.md, enrollment.md and review-security.md. Trace approval, authority changes, export, backup rollback, rekey and recovery. Identify violated invariants with evidence and propose tests. Do not use real credentials, change files or contact live systems.

### Rendering review

> Follow review-rendering.md. Compare [fixture] with the canonical packing and rendering rules. Check orientation, legibility, colour mapping, QR contents and fingerprints. Report differences and untested assumptions without modifying the checkout.

### Handover

> Report changed repositories and commits, sibling revisions, scope, commands and results, hardware evidence, interface changes, deviations, unresolved risks and the next independent task. Say exactly which checks you did not run.

### Resume

> Read the latest handover, git status, recent commits, local instructions and shared milestone. Reconcile any moved sibling dependency. Resume only the stated incomplete work. Ask about conflicting edits before overwriting them.

## What counts as evidence

**Implemented** means source exists. **Build verified** names a successful target build. **Hardware verified** names an observed physical result. **Integrated** names the components exercised together. Do not upgrade one claim into another. The operator normally flashes and observes the physical board. Provide an exact command for the selected port and expected output once the image exists. Use a per-terminal `ESPFLASH_PORT`. Direct device access needs an explicit assignment.
