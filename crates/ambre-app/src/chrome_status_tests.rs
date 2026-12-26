use super::*;

/// `CHROME-483`: the toast of a refusal by the cap names whose space is
/// full: the user's, with its cap, or that of another owner.
#[test]
fn the_toast_of_the_cap_names_whose_space_is_full() {
    let me = ambre_core::id::Id::<ambre_core::id::User>::mint();
    let other = ambre_core::id::Id::<ambre_core::id::User>::mint();
    assert_eq!(CapHold::of(Some(me), Some(me)), CapHold::Mine);
    assert_eq!(CapHold::of(None, Some(me)), CapHold::Mine);
    assert_eq!(CapHold::of(Some(other), Some(me)), CapHold::Owner);
    let space = ambre_bus::StorageUse {
        cap: ambre_core::Count::<ambre_core::Octets>::new(200_000_000),
        stored: ambre_core::Count::<ambre_core::Octets>::new(200_000_000),
    };
    assert_eq!(
        CapHold::Mine.toast(Some(space)),
        "Storage full: your account uses 200\u{a0}MB of 200\u{a0}MB. Your change stays on this device until space is freed."
    );
    assert_eq!(
        CapHold::Owner.toast(Some(space)),
        "Storage full: the owner of this document has no space left. Your change stays on this device until they free space."
    );
}

/// `CHROME-672`: the loading screen covers the page from the address on,
/// before the engine is bound to the document it names. It leaves the home
/// alone, and stays until the view shows the content.
#[test]
fn the_loading_screen_rises_with_the_address() {
    let (left, asked) = (
        ambre_core::id::Id::<ambre_core::id::Document>::mint(),
        ambre_core::id::Id::<ambre_core::id::Document>::mint(),
    );
    let at = |hydrating| ChromeStatus {
        hydrating,
        ..ChromeStatus::default()
    };
    assert!(at(Hydration::Idle).loads(Some(asked), Some(left)));
    assert!(at(Hydration::Idle).loads(Some(asked), None));
    for opening in [Hydration::Hydrating, Hydration::Settling] {
        assert!(at(opening).loads(Some(asked), Some(asked)));
    }
    assert!(!at(Hydration::Idle).loads(Some(asked), Some(asked)));
    assert!(!at(Hydration::Idle).loads(None, Some(left)));
}
