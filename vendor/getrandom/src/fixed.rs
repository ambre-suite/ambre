//! Ambre patch: a sequence of bytes that needs no import, for a module that
//! reaches nothing outside its own memory.
//!
//! It is no source of entropy. It serves the throwaway identifiers a library
//! draws while a module reads bytes, which never leave the module.
use crate::{util::uninit_slice_fill_zero, Error};
use core::{
    mem::MaybeUninit,
    sync::atomic::{AtomicU32, Ordering},
};

static DRAWN: AtomicU32 = AtomicU32::new(1);

pub fn getrandom_inner(dest: &mut [MaybeUninit<u8>]) -> Result<(), Error> {
    for chunk in uninit_slice_fill_zero(dest).chunks_mut(4) {
        // The finalizer of MurmurHash3 spreads a counter over the four bytes.
        let mut word = DRAWN.fetch_add(1, Ordering::Relaxed);
        word = (word ^ (word >> 16)).wrapping_mul(0x85eb_ca6b);
        word = (word ^ (word >> 13)).wrapping_mul(0xc2b2_ae35);
        word ^= word >> 16;
        chunk.copy_from_slice(&word.to_le_bytes()[..chunk.len()]);
    }
    Ok(())
}
