# Independent review

Review a stable diff or a specified document set. Read the local instructions, relevant [milestone](milestones.md) and canonical specification. Work read-only unless explicitly assigned fixes. For design review compare actual documents, follow cross-links and walk one successful update and one failure end to end. For code review trace concrete data and error paths. Identify what the available evidence cannot establish.

1. Does the change satisfy its milestone without activating deferred dependencies or services?
2. Can two consumers interpret the same bytes differently? Check limits, version handling, examples, units, defaults and unsupported inputs.
3. Trace acceptance, persistence, duplicate delivery, reboot and recovery. Does the prior usable state survive failures? Do acknowledgements identify their actor?
4. Check stale or concurrent updates, bounded work, shutdown behaviour, dependency cost and test coverage. Verify public examples use fictional data.
5. Use [embedded](review-embedded.md), [security](review-security.md) or [rendering](review-rendering.md) checks as applicable.

Report findings by severity with path and line, triggering conditions, impact, expected behaviour, suggested correction and a regression check. Mark uncertainty. Critical means credible data loss, compromise, bricking or a fundamental failure. High means a substantial functional or reliability defect. Medium is a recoverable defect or material resource problem. Low is a small correctness or maintenance concern. Separate optional suggestions. If clean, say so and list remaining unverified areas. Do not manufacture findings.
