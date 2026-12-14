//! The count of failures in a row a retry backs off by.

/// How many times in a row one request has failed: the count a retry
/// backs off by.
pub enum Failures {}

impl crate::NarrowCount for Failures {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("FailureCount");
}
