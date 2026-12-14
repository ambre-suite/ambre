use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::http::{Credential, TokenPair};

/// A sign-out during `/auth/me` empties the store: the unlock fails, and
/// no token pair reaches the session.
#[test]
fn an_unlock_whose_store_emptied_fails_with_no_session() {
    let store: http::TokenStore = Rc::new(RefCell::new(None));
    let Err(failure) = session_tokens(&store) else {
        panic!("an empty store announced a session");
    };
    let LogicEvent::AuthError { cause } = *failure else {
        panic!("the failure is {failure:?}");
    };
    assert_eq!(cause, AuthFailure::SessionEnded);
}

/// A held pair is the one the session announces, shared with the store.
#[test]
fn an_unlock_announces_the_pair_the_store_holds() {
    let pair = TokenPair::new(
        Credential::new("acc-s3cr3t".to_owned()),
        Credential::new("ref-s3cr3t".to_owned()),
        ambre_core::TimeSpan::<ambre_core::Sec>::new(900),
    );
    let store: http::TokenStore = Rc::new(RefCell::new(Some(pair.clone())));
    let announced = session_tokens(&store).expect("the store holds a pair");
    assert!(announced.access_token().matches(pair.access_token()));
    assert!(announced.refresh_token().matches(pair.refresh_token()));
}
