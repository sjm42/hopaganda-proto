# Security review supplement

Use [general review](review.md), [trust transitions](../docs/enrollment.md) and [security design](../docs/security.md). Use fictional credentials and local fixtures only.

- Trace initial trust, operator confirmation binding, changed identities, rejection, role transitions, revocation and reset. Verify recovery cannot silently change managed authority.
- Check public reads, content writes, firmware updates, protected backup and restore separately. Displayable data is allowed in logs. Reject leakage of management secrets into logs, ordinary API reads, support reports or Git.
- Confirm complete development backup, protection of any production export and safe restore after stale counters. Review atomicity and recovery when storage fails.
- Trace authorization of every message and binding to its target. Check broker failure defaults, retained data and duplicate one-time operations.
- For experimental crypto inspect protocol provenance, vectors, authenticated transcript, entropy, directional keys, nonce reservation, replay state, downgrade handling, interrupted rotation and recovery. Separate algorithm selection from demonstrated system security.
- State the limits of the review. Independent engineering review is not a cryptographic audit.
