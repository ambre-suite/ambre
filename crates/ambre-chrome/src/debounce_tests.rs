use super::*;
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn host_call_runs_immediately() {
    // On the host the closure fires synchronously, so the flag flips at once.
    let d = Debouncer::new();
    let flag = Rc::new(RefCell::new(false));
    let f = flag.clone();
    d.call(Duration::from_millis(100), move || *f.borrow_mut() = true);
    assert!(*flag.borrow());
}
