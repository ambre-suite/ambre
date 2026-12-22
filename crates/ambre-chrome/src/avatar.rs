//! The avatar of a user: the picture they set, or their initials on their
//! identity colour (the profile spec). Every application draws it through
//! here, from the one [`AvatarBook`] of the page, so one user reads the same
//! everywhere (`PROFILE-001`).
//!
//! The colour comes from the caller, derived from the user's identifier by the
//! shared presence helper. This crate takes no dependency on the draw layer.

use std::collections::HashMap;

use ambre_core::id::{Avatar as AvatarId, Id, User};
use ambre_core::{Rgb, Rule, Validated};
use leptos::either::Either;
use leptos::prelude::*;

/// The address the page draws an avatar picture from. It is an object URL
/// the page minted from the bytes the relay served, so no view reaches the
/// network for it.
pub enum PictureSource {}

/// A text that is no object URL of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotAPictureSource;

impl std::fmt::Display for NotAPictureSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("an avatar picture is drawn from an object URL alone")
    }
}

impl Rule for PictureSource {
    type Error = NotAPictureSource;

    fn admit(text: String) -> Result<String, NotAPictureSource> {
        if text.starts_with("blob:") {
            Ok(text)
        } else {
            Err(NotAPictureSource)
        }
    }
}

/// A picture the page holds for one user: the id the relay named it by, and
/// the address the page draws it from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldPicture {
    pub avatar: Id<AvatarId>,
    pub source: Validated<PictureSource>,
}

/// The avatar pictures the page holds, by user. The page provides one as a
/// context, and every view that draws a user reads it. A user it holds no
/// picture of shows the initials (`PROFILE-002`, `PROFILE-006`).
#[derive(Clone, Copy)]
pub struct AvatarBook {
    pictures: RwSignal<HashMap<Id<User>, HeldPicture>>,
}

impl Default for AvatarBook {
    fn default() -> Self {
        Self::new()
    }
}

impl AvatarBook {
    /// A book that holds no picture.
    #[must_use]
    pub fn new() -> Self {
        Self {
            pictures: RwSignal::new(HashMap::new()),
        }
    }

    /// The address the picture of `user` is drawn from, read under tracking
    /// so a view redraws when it changes.
    #[must_use]
    pub fn source_of(&self, user: Id<User>) -> Option<Validated<PictureSource>> {
        self.pictures
            .with(|held| held.get(&user).map(|picture| picture.source.clone()))
    }

    /// Holds `picture` for `user`, and hands back the one it replaces, whose
    /// address the caller releases.
    pub fn hold(&self, user: Id<User>, picture: HeldPicture) -> Option<HeldPicture> {
        let mut replaced = None;
        self.pictures
            .update(|held| replaced = held.insert(user, picture));
        replaced
    }

    /// Drops the picture of `user`, so the initials show again, and hands it
    /// back for the caller to release.
    pub fn drop_picture(&self, user: Id<User>) -> Option<HeldPicture> {
        let mut dropped = None;
        self.pictures.update(|held| dropped = held.remove(&user));
        dropped
    }
}

/// The face of an avatar: the picture the page's book holds for `user`, or
/// `initials` when it holds none or no book is provided.
pub fn avatar_face(
    user: Signal<Option<Id<User>>>,
    initials: impl Fn() -> String + Send + Sync + 'static,
) -> impl IntoView {
    let book = use_context::<AvatarBook>();
    move || {
        let source = book.and_then(|book| user.get().and_then(|user| book.source_of(user)));
        match source {
            Some(source) => Either::Left(view! {
                <img class="ambre-avatar-picture" src=source.into_string() alt="" draggable="false" />
            }),
            None => Either::Right(initials()),
        }
    }
}

/// Up to two uppercase initials of a display name. Two words give the first
/// letter of each, and a single word its first two letters. A name with no
/// letter reads as a dash.
pub fn avatar_initials(name: &str) -> String {
    let mut words = name.split_whitespace();
    let letters: String = match (words.next(), words.next()) {
        (Some(first), Some(second)) => first
            .chars()
            .take(1)
            .chain(second.chars().take(1))
            .collect(),
        (Some(only), None) => only.chars().take(2).collect(),
        (None, _) => String::new(),
    };
    if letters.is_empty() {
        "-".to_owned()
    } else {
        letters.to_uppercase()
    }
}

/// A user's initials on their identity colour. The name is the title, so a
/// pointer reads it whole. A screen reader skips the initials, and reads the
/// name beside the avatar instead.
#[component]
pub fn Avatar(
    /// The display name the initials come from.
    #[prop(into)]
    name: Signal<ambre_core::Validated<ambre_core::DisplayName>>,
    /// The colour of the user's identity.
    #[prop(into)]
    color: Signal<Rgb>,
    /// The user, whose picture shows in place of the initials once the
    /// page holds one (`PROFILE-003`).
    #[prop(optional, into)]
    user: Signal<Option<Id<User>>>,
) -> impl IntoView {
    view! {
        <span
            class="ambre-avatar"
            aria-hidden="true"
            title=move || name.get().into_string()
            style:background=move || color.get().to_string()
            style:color=move || color.get().initials_ink().to_string()
        >
            {avatar_face(user, move || name.with(|name| avatar_initials(name.as_str())))}
        </span>
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "avatar_tests.rs"]
mod tests;
