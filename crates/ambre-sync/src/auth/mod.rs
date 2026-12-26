use ambre_bus::AuthFailure;
use ambre_core::Flag as _;
use ambre_protocol::master_rotation::{MasterRotation, SealedSeed};

use super::*;

use keys::{NewKeys, OpenedKeys, StoredKeys, UnlockFailure, open_keys, store_new_keys};
use reseal::open_stored_seed;
pub(crate) use reseal::seal_seed;
pub(crate) use reseal::{KeyWriteFailure, open_account};
#[cfg(test)]
use reseal::{recover_session, reseal_changed_passphrase, reseal_recovered_seed, reseal_refused};

/// The account keys the relay stores: their creation at setup, and their open at unlock.
mod keys;
/// The reseal of the master seed under a new passphrase: a change, or a recovery.
mod reseal;
/// The unlock, the sign-ins, the set-up of the keys and the sign-out.
mod sign_in;
#[cfg(test)]
pub(crate) use sign_in::finish_sign_out;
use sign_in::session_tokens;
/// The sign-in through a provider, and its return.
#[cfg(test)]
mod provider_tests;
/// The set-up of the account keys.
#[cfg(test)]
mod set_up_keys_tests;
/// The unit tests of the sign-ins and the sign-out.
#[cfg(test)]
#[path = "sign_in_tests.rs"]
mod tests;
/// The unlock of an account.
#[cfg(test)]
mod unlock_tests;
