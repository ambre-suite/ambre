use super::*;
use ambre_core::index::Pos;

fn standing(call: CallPhase) -> Standing {
    Standing {
        aimed: Aimed::Nowhere,
        callee: Callee::Channel,
        spaces: Len::new(1),
        call,
        camera: Camera::Off,
        audio_only: AudioOnly::Off,
        share: Share::Off,
        fill: Fill::Band,
        paging: Paging {
            page: Pos::ZERO,
            pages: Len::new(1),
        },
        rings: Rings::Quiet,
    }
}

/// Every command that waits for a message, a call, a ring or a space says so
/// (`CHROME-727`).
#[test]
fn a_command_says_what_it_waits_for() {
    let idle = standing(CallPhase::Idle);
    for (id, why) in [
        (REPLY, Some(NO_MESSAGE)),
        (DELETE, Some(NO_MESSAGE)),
        (START_CALL, None),
        (HANG_UP, Some(NO_CALL)),
        (PIN, Some(NO_CALL)),
        (ACCEPT, Some(NO_RING)),
        (SHOW_SPACE[0], None),
        (SHOW_SPACE[1], Some(NO_SPACE)),
        (super::super::SEARCH, None),
    ] {
        assert_eq!(idle.why_off(id), why, "{id:?}");
    }
    let aimed = Standing {
        aimed: Aimed::AtMessage,
        ..idle
    };
    assert_eq!(aimed.why_off(REPLY), None);
    let ringing = Standing {
        rings: Rings::Here,
        ..idle
    };
    assert_eq!(ringing.why_off(ACCEPT), None);
    let alone = |callee| Standing { callee, ..idle }.why_off(START_CALL);
    assert_eq!(alone(Callee::NoChannel), Some(NO_CHANNEL));
    assert_eq!(alone(Callee::Nobody), Some(NOBODY));
}

/// In a call, one verb of each pair runs, and the other says why not.
#[test]
fn in_a_call_one_verb_of_each_pair_runs() {
    let live = standing(CallPhase::InCall(Microphone::Live));
    for (runs, off, why) in [
        (MUTE, UNMUTE, IS_LIVE),
        (CAMERA_ON, CAMERA_OFF, CAMERA_RESTS),
        (SHARE_SCREEN, STOP_SHARING, SHARES_NONE),
        (FILL, SHRINK, IS_BAND),
        (HANG_UP, START_CALL, IN_CALL),
        (PARTICIPANTS, NEXT_PAGE, NO_PAGE),
        (DEVICES, PREVIOUS_PAGE, NO_PAGE),
        (BACK_TO_CALL, UNPIN, ON_A_PICTURE),
    ] {
        assert_eq!(live.why_off(runs), None, "{runs:?}");
        assert_eq!(live.why_off(off), Some(why), "{off:?}");
    }
    let turned = Standing {
        call: CallPhase::InCall(Microphone::Muted),
        camera: Camera::On,
        share: Share::On,
        fill: Fill::Region,
        ..live
    };
    for (runs, off, why) in [
        (UNMUTE, MUTE, IS_MUTED),
        (CAMERA_OFF, CAMERA_ON, CAMERA_RUNS),
        (STOP_SHARING, SHARE_SCREEN, SHARES),
        (SHRINK, FILL, IS_FILLED),
    ] {
        assert_eq!(turned.why_off(runs), None, "{runs:?}");
        assert_eq!(turned.why_off(off), Some(why), "{off:?}");
    }
    let silent = Standing {
        audio_only: AudioOnly::On,
        ..live
    };
    assert_eq!(silent.why_off(CAMERA_ON), Some(HELD_OFF));
    let asks = Standing {
        camera: Camera::Asking,
        share: Share::Asking,
        ..live
    };
    assert_eq!(asks.why_off(CAMERA_ON), Some(ASKED));
    assert_eq!(asks.why_off(STOP_SHARING), Some(ASKED));
}
