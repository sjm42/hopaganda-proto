use hopaganda_proto::{
    Content, DeviceId, Error, Operation, Target,
    state::{Decision, Delivery, Source, managed, standalone},
};

fn submission(text: &'static str, revision: u64) -> Content<'static> {
    Content {
        target: Target::Relay(DeviceId([0, 0x11, 0x22, 0x33, 0x44, 0x55])),
        revision,
        issued_at: None,
        operation: Operation::PlainText(text.into()),
    }
}

#[test]
fn retained_a_after_rest_b_and_reboot_is_ignored_but_a_live_repeat_wins() {
    let a = submission("A", 100);
    let b = submission("B", 7);
    let saved = Source {
        topic: "hopaganda/v1/relay/001122334455/set/text",
        fingerprint: b"A",
    };
    let retained = |incoming, last_for_topic| Delivery::Retained {
        incoming,
        last_for_topic,
    };
    assert_eq!(standalone(None, &a, retained(saved, None)), Ok(Decision::Replace));
    // The relay restores B and the last source for this exact topic independently.
    assert_eq!(
        standalone(Some(&b), &a, retained(saved, Some(saved))),
        Ok(Decision::Ignore)
    );
    assert_eq!(standalone(Some(&b), &a, Delivery::Live), Ok(Decision::Replace));
    let local_a = submission("A", 8);
    assert_eq!(standalone(Some(&local_a), &a, Delivery::Live), Ok(Decision::Unchanged));

    for other in [
        Source {
            topic: "hopaganda/v1/relay/001122334455/set/json",
            ..saved
        },
        Source {
            topic: "other/relay/001122334455/set/text",
            ..saved
        },
        Source {
            fingerprint: b"C",
            ..saved
        },
    ] {
        assert_eq!(
            standalone(Some(&b), &a, retained(saved, Some(other))),
            Ok(Decision::Replace)
        );
    }
}

#[test]
fn managed_revisions_use_exact_equality_standalone_ignores_metadata() {
    let current = submission("A", 7);
    assert_eq!(managed(&current, &submission("B", 6)), Ok(Decision::Ignore));
    assert_eq!(managed(&current, &current), Ok(Decision::Unchanged));
    assert_eq!(managed(&current, &submission("A", 8)), Ok(Decision::Replace));
    assert_eq!(managed(&current, &submission("B", 7)), Err(Error::RevisionConflict));
    let mut incoming = submission("A", 7);
    incoming.issued_at = Some(0);
    assert_eq!(managed(&current, &incoming), Err(Error::RevisionConflict));
    assert_eq!(
        standalone(Some(&current), &incoming, Delivery::Live),
        Ok(Decision::Unchanged)
    );
    incoming.target = Target::Display(DeviceId([0; 6]));
    assert_eq!(managed(&current, &incoming), Err(Error::TargetMismatch));
    assert_eq!(
        standalone(Some(&current), &incoming, Delivery::Live),
        Err(Error::TargetMismatch)
    );
}

#[test]
fn removing_an_override_and_blanking_are_distinct() {
    let mut current = submission("", 1);
    let mut next = current.clone();
    current.operation = Operation::Blank;
    assert_eq!(standalone(Some(&current), &next, Delivery::Live), Ok(Decision::Replace));
    next.operation = Operation::RemoveOverride;
    assert_eq!(standalone(Some(&current), &next, Delivery::Live), Ok(Decision::Replace));
}
