use super::*;

fn device(kind: DeviceKind, id: &str, label: &str) -> Device {
    Device {
        kind,
        id: Opaque::new(id),
        label: Opaque::new(label),
    }
}

/// `MURMURE-607`, `MURMURE-609`: a browser that names its devices shows the default
/// microphone, then each one. A browser that routes shows the speakers the same way, and
/// one that cannot route shows no choice of speaker.
#[test]
fn the_panel_lists_each_named_device_after_the_default_one() {
    let listed = [
        device(DeviceKind::Microphone, "m1", "Desk microphone"),
        device(DeviceKind::Speaker, "s1", "Desk speaker"),
        device(DeviceKind::Microphone, "m2", "USB headset"),
    ];
    let panel = Panel::of(&listed, Routing::Chosen);
    assert_eq!(panel.names, Names::Shown);
    assert_eq!(panel.names.hint(), None);
    let labels = |entries: &[Entry], kind| -> Vec<String> {
        entries.iter().map(|e| e.label(kind).to_owned()).collect()
    };
    assert_eq!(
        labels(&panel.microphones, DeviceKind::Microphone),
        ["Default microphone", "Desk microphone", "USB headset"]
    );
    let speakers = panel
        .speakers
        .expect("a browser that routes offers speakers");
    assert_eq!(
        labels(&speakers, DeviceKind::Speaker),
        ["Default speaker", "Desk speaker"]
    );
    assert_eq!(
        panel.microphones[2].choice(),
        DeviceChoice::Chosen(Opaque::new("m2"))
    );
    assert_eq!(panel.microphones[0].choice(), DeviceChoice::Default);

    // No `setSinkId`, or no output by its identifier: no control that does nothing.
    assert_eq!(Panel::of(&listed, Routing::Fixed).speakers, None);
    assert_eq!(Panel::of(&listed[..1], Routing::Chosen).speakers, None);
}

/// `MURMURE-608`: before the grant of the microphone, the browser lists devices with no
/// identifier and no label. The panel shows the default microphone alone, and says why.
#[test]
fn before_the_grant_the_panel_shows_the_default_microphone_alone_and_says_why() {
    let listed = [
        device(DeviceKind::Microphone, "", ""),
        device(DeviceKind::Speaker, "", ""),
    ];
    let panel = Panel::of(&listed, Routing::Chosen);
    assert_eq!(panel.microphones, [Entry::Default]);
    assert_eq!(panel.names, Names::Hidden);
    assert!(panel.names.hint().is_some());
    assert_eq!(panel.speakers, None);
    // An empty list hides nothing: the default one serves.
    assert_eq!(
        Panel::of(&[], Routing::Chosen).microphones,
        [Entry::Default]
    );
}

/// `CALL-081`, `CALL-083`: a chosen device the browser no longer lists gives
/// way to the default one, and reads as gone. The default choice never does.
#[test]
fn a_chosen_device_that_went_away_resolves_to_the_default_one() {
    let listed = [device(DeviceKind::Microphone, "m1", "Desk microphone")];
    let chosen = DeviceChoice::Chosen(Opaque::new("m1"));
    assert_eq!(
        chosen.resolve(&listed),
        Resolved::Chosen(&Opaque::new("m1"))
    );
    assert_eq!(chosen.resolve(&[]), Resolved::Gone);
    assert_eq!(DeviceChoice::Default.resolve(&[]), Resolved::Default);
    assert_ne!(Fallback::Microphone.notice(), Fallback::Speaker.notice());
    assert!(Fallback::Microphone.notice().contains("default"));
    assert!(Fallback::Speaker.notice().contains("default"));
}

/// `MURMURE-612`: the choice reads back from the local storage as it was stored, and the
/// default one stores nothing.
#[test]
fn a_choice_reads_back_from_the_local_storage() {
    let chosen = DeviceChoice::Chosen(Opaque::new("m2"));
    assert_eq!(DeviceChoice::from_stored(chosen.stored().cloned()), chosen);
    assert_eq!(DeviceChoice::Default.stored(), None);
    assert_eq!(DeviceChoice::from_stored(None), DeviceChoice::Default);
    assert_eq!(
        DeviceChoice::from_stored(Some(Opaque::default())),
        DeviceChoice::Default
    );
    assert_ne!(
        DeviceKind::Microphone.storage_key().as_str(),
        DeviceKind::Speaker.storage_key().as_str()
    );
}

/// `MURMURE-916`, `MURMURE-917`: the audio-only switch reads back from the word the local
/// storage keeps, and off keeps no entry. A stray word reads off, so it never takes the videos of
/// a call away.
#[test]
fn the_audio_only_switch_reads_back_from_the_local_storage() {
    assert_eq!(AudioOnly::default(), AudioOnly::Off);
    for switch in [AudioOnly::Off, AudioOnly::On] {
        assert_eq!(AudioOnly::from_stored(switch.to_stored()), switch);
        assert_eq!(AudioOnly::from_checked(switch.is_on()), switch);
    }
    assert_eq!(AudioOnly::Off.to_stored(), None);
    assert_eq!(AudioOnly::from_stored(None), AudioOnly::Off);
    assert_eq!(AudioOnly::from_stored(Some("")), AudioOnly::Off);
    assert_eq!(AudioOnly::from_stored(Some("true")), AudioOnly::Off);
    assert_eq!(
        AudioOnly::storage_key().as_str(),
        "ambre.call.audio_only",
        "the key the belt reads"
    );
}
