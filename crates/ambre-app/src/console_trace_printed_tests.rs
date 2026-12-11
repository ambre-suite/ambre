use std::cell::RefCell;

use super::{ConsoleLine, TimingMark};

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Printed {
    Line(ConsoleLine),
    Mark(TimingMark),
}

thread_local! {
    static PRINTED: RefCell<Vec<Printed>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn push(printed: Printed) {
    PRINTED.with(|all| all.borrow_mut().push(printed));
}

/// Everything printed on this thread since the last call.
pub(super) fn take() -> Vec<Printed> {
    PRINTED.with(|all| all.take())
}
