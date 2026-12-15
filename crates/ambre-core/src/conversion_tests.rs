//! The written `Debug` of [`StopCause`].

use super::{ConverterRefusal, FileRefusal, StopCause};
use crate::status::ApiFailure;

/// [`StopCause`] with the derived `Debug` it carried before, variant for
/// variant: the reference the written impl is held to.
#[derive(Debug)]
#[expect(dead_code, reason = "the derived Debug alone reads the fields")]
enum Derived {
    ConverterUnavailable,
    ConverterBusy,
    ConverterRefused(ConverterRefusal),
    ConverterStopped,
    FileRefused(FileRefusal),
    ConverterAnswered,
    OtherFamily,
    Misrouted,
    NotInBuild,
    NotAvailable,
    FontsLoading,
    NothingToConvert,
    SourceGone,
    DocumentUnreadable,
    FormUnreadable,
    SealFailed,
    PastBound,
    UploadFailed(ApiFailure),
    WriteRefused,
}

/// Each cause beside its derived twin. The match is exhaustive, so a new
/// variant fails to compile here until its twin is added.
fn twin(cause: StopCause) -> Derived {
    match cause {
        StopCause::ConverterUnavailable => Derived::ConverterUnavailable,
        StopCause::ConverterBusy => Derived::ConverterBusy,
        StopCause::ConverterRefused(r) => Derived::ConverterRefused(r),
        StopCause::ConverterStopped => Derived::ConverterStopped,
        StopCause::FileRefused(r) => Derived::FileRefused(r),
        StopCause::ConverterAnswered => Derived::ConverterAnswered,
        StopCause::OtherFamily => Derived::OtherFamily,
        StopCause::Misrouted => Derived::Misrouted,
        StopCause::NotInBuild => Derived::NotInBuild,
        StopCause::NotAvailable => Derived::NotAvailable,
        StopCause::FontsLoading => Derived::FontsLoading,
        StopCause::NothingToConvert => Derived::NothingToConvert,
        StopCause::SourceGone => Derived::SourceGone,
        StopCause::DocumentUnreadable => Derived::DocumentUnreadable,
        StopCause::FormUnreadable => Derived::FormUnreadable,
        StopCause::SealFailed => Derived::SealFailed,
        StopCause::PastBound => Derived::PastBound,
        StopCause::UploadFailed(f) => Derived::UploadFailed(f),
        StopCause::WriteRefused => Derived::WriteRefused,
    }
}

/// The written `Debug` of [`StopCause`] reads as the derive did, the pretty
/// form included.
#[test]
fn a_stop_cause_debugs_as_its_derive_did() {
    let causes = [
        StopCause::ConverterUnavailable,
        StopCause::ConverterBusy,
        StopCause::ConverterRefused(ConverterRefusal::NoFetch),
        StopCause::ConverterStopped,
        StopCause::FileRefused(FileRefusal::Empty),
        StopCause::ConverterAnswered,
        StopCause::OtherFamily,
        StopCause::Misrouted,
        StopCause::NotInBuild,
        StopCause::NotAvailable,
        StopCause::FontsLoading,
        StopCause::NothingToConvert,
        StopCause::SourceGone,
        StopCause::DocumentUnreadable,
        StopCause::FormUnreadable,
        StopCause::SealFailed,
        StopCause::PastBound,
        StopCause::UploadFailed(ApiFailure::NoAnswer),
        StopCause::WriteRefused,
    ];
    for cause in causes {
        assert_eq!(format!("{cause:?}"), format!("{:?}", twin(cause)));
        assert_eq!(format!("{cause:#?}"), format!("{:#?}", twin(cause)));
    }
}
