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
