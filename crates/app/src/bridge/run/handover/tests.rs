use super::*;

#[test]
fn start_uncertain_is_never_reported_as_a_no_child_refusal() {
    assert_eq!(failure(HandoverError::StartUncertain), Failure::Uncertain);
    assert_eq!(failure(HandoverError::PasteIncomplete { bytes_written: Some(3) }), Failure::Uncertain);
    assert!(Failure::Uncertain.message().contains("may have started"));
    assert!(
        failure(HandoverError::Refused(HandoverRefusal::Unsupported))
            .message()
            .contains("lacks checked handover support")
    );
}

#[test]
fn an_unexpected_observation_outcome_cannot_claim_a_launch_occurred() {
    let failure = observation_failure(HandoverError::StartUncertain);
    assert!(failure.message().contains("source check couldn't complete"));
    assert!(!failure.message().contains("may have started"));
}

#[test]
fn every_refusal_variant_has_a_human_readable_message() {
    let all = [
        HandoverRefusal::Unsupported,
        HandoverRefusal::NotOwner,
        HandoverRefusal::SourceUnavailable,
        HandoverRefusal::SourceChanged,
        HandoverRefusal::Shared,
        HandoverRefusal::StarterNotOwner,
        HandoverRefusal::FolderChanged,
        HandoverRefusal::CommandChanged,
        HandoverRefusal::InvalidRequest,
        HandoverRefusal::TargetUnavailable,
        HandoverRefusal::InputUnavailable,
        HandoverRefusal::AlreadyAttempted,
        HandoverRefusal::Restarting,
        HandoverRefusal::StartFailed,
    ];
    for variant in all {
        let message = refusal(variant).message();
        let debug = format!("{variant:?}");
        assert!(!message.contains(&debug), "variant {debug} leaked raw debug name into {message:?}");
    }
}
