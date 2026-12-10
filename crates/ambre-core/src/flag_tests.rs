use core::marker::PhantomData;

use super::Flag;

define_flag! {
    /// A test flag.
    pub enum Pin {
        /// The value that was `false`.
        Loose,
        /// The value that was `true`.
        Fixed,
    }

    /// A flag of the crate alone.
    pub(crate) enum Shared {
        /// The value that was `false`.
        Apart,
        /// The value that was `true`.
        Joined,
    }

    /// A flag of this module alone.
    enum Own {
        /// The value that was `false`.
        Off,
        /// The value that was `true`.
        On,
    }
}

/// Reads whether `T` implements `From<bool>`: the inherent constant
/// applies when the bound holds, the trait constant otherwise.
struct Probe<T>(PhantomData<T>);

trait NoFromBool {
    const FROM_BOOL: bool = false;
}

impl<T> NoFromBool for Probe<T> {}

impl<T: From<bool>> Probe<T> {
    const FROM_BOOL: bool = true;
}

#[test]
fn a_flag_has_no_from_bool_so_from_bool_is_the_one_way_in() {
    // The probe answers true for a type that has the conversion.
    let answers = [
        Probe::<bool>::FROM_BOOL,
        Probe::<Pin>::FROM_BOOL,
        Probe::<Shared>::FROM_BOOL,
        Probe::<Own>::FROM_BOOL,
    ];
    assert_eq!(answers, [true, false, false, false]);
}

#[test]
fn a_flag_takes_any_visibility() {
    let stored = [false, true];
    assert_eq!(
        stored.map(Shared::from_bool),
        [Shared::Apart, Shared::Joined]
    );
    assert_eq!(Own::default(), Own::Off);
    assert!(Own::On.as_bool());
}

#[test]
fn a_flag_reads_false_as_its_first_variant() {
    assert_eq!(Pin::default(), Pin::Loose);
    let stored = [false, true];
    assert_eq!(stored.map(Pin::from_bool), [Pin::Loose, Pin::Fixed]);
    assert!(Pin::Loose < Pin::Fixed);
    assert!(!Pin::Loose.as_bool());
}

#[test]
fn a_flag_crosses_json_as_a_plain_bool() {
    for (flag, text) in [(Pin::Loose, "false"), (Pin::Fixed, "true")] {
        assert_eq!(serde_json::to_string(&flag).expect("a flag encodes"), text);
        let back: Pin = serde_json::from_str(text).expect("a bool decodes");
        assert_eq!(back, flag);
    }
}

#[test]
fn a_flag_crosses_postcard_as_the_byte_of_its_bool() {
    for (flag, value) in [(Pin::Loose, false), (Pin::Fixed, true)] {
        let bytes = postcard::to_allocvec(&flag).expect("a flag encodes");
        assert_eq!(
            bytes,
            postcard::to_allocvec(&value).expect("a bool encodes")
        );
        let back: Pin = postcard::from_bytes(&bytes).expect("a bool decodes");
        assert_eq!(back, flag);
    }
}
