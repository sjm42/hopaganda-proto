//! Pure decisions for validated, authorized inputs in one authority namespace.
//! Callers persist source bookkeeping and desired state together before reporting acceptance.
use core::cmp::Ordering;

use crate::{Content, Error};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Decision {
    /// Persist the replacement. Standalone authorities must assign a local revision first.
    Replace,
    /// Preserve the revision and timestamp. Record any new standalone source fingerprint.
    Unchanged,
    /// Discard a superseded managed revision or a retained standalone replay.
    Ignore,
}

/// Compare a managed submission to the current record for its target.
/// Canonical decoding ensures identical fields also mean identical bytes.
pub fn managed(current: &Content<'_>, incoming: &Content<'_>) -> Result<Decision, Error> {
    if incoming.target != current.target {
        return Err(Error::TargetMismatch);
    }
    match incoming.revision.cmp(&current.revision) {
        Ordering::Less => Ok(Decision::Ignore),
        Ordering::Greater => Ok(Decision::Replace),
        Ordering::Equal if incoming == current => Ok(Decision::Unchanged),
        Ordering::Equal => Err(Error::RevisionConflict),
    }
}

/// The next central revision Politburo issues on a stream: the issue time in Unix milliseconds, or one above the
/// last issued revision when the clock is behind it. A database restored from an older snapshot therefore issues
/// revisions above what relays accepted before the restore.
pub fn next_revision(now_ms: u64, last: u64) -> u64 {
    now_ms.max(last.saturating_add(1))
}

/// Whether a relay accepts a managed settings or displays record at `incoming` when it holds `current`.
/// `identical` says whether the incoming record's bytes equal the held record's. A lower revision is a stale
/// retained copy; the same revision with other bytes is a conflict.
pub fn stream(current: Option<u64>, incoming: u64, identical: bool) -> Result<Decision, Error> {
    if incoming == 0 {
        return Err(Error::ZeroRevision);
    }
    match current.map(|c| incoming.cmp(&c)) {
        None | Some(Ordering::Greater) => Ok(Decision::Replace),
        Some(Ordering::Less) => Ok(Decision::Ignore),
        Some(Ordering::Equal) if identical => Ok(Decision::Unchanged),
        Some(Ordering::Equal) => Err(Error::RevisionConflict),
    }
}

/// A private source identity. Use the exact topic including root and suffix,
/// and either the original bytes or their stable digest, consistently.
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct Source<'a> {
    pub topic: &'a str,
    pub fingerprint: &'a [u8],
}

#[derive(Clone, Copy)]
pub enum Delivery<'a> {
    Live,
    Retained {
        incoming: Source<'a>,
        last_for_topic: Option<Source<'a>>,
    },
}

/// Compare standalone logical content only after filtering retained replays.
/// REST and fresh MQTT submissions are live. Never compare publisher and local revisions.
pub fn standalone(
    current: Option<&Content<'_>>,
    incoming: &Content<'_>,
    delivery: Delivery<'_>,
) -> Result<Decision, Error> {
    if current.is_some_and(|c| c.target != incoming.target) {
        return Err(Error::TargetMismatch);
    }
    if let Delivery::Retained {
        incoming,
        last_for_topic: Some(last),
    } = delivery
        && incoming == last
    {
        return Ok(Decision::Ignore);
    }
    if current.is_some_and(|c| c.operation == incoming.operation) {
        return Ok(Decision::Unchanged);
    }
    Ok(Decision::Replace)
}
