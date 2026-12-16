//! The attachments of a message
//! (`specs/5-Murmure/features/ambre-spec-murmure-attachments.md`).
//!
//! A message holds each file by its address, its name, its media type and its
//! size, never its bytes (`MURMURE-017`). The bytes travel sealed through the
//! shared media flow, uploaded before the message is sent (`MURMURE-132`).
//! The list is written with the message and never changes after, so two
//! peers never race on it.

use crate::message::Attachment;
use ambre_bus::{ContentHash, MediaType, Octets};
use ambre_core::Count;
use ambre_core::Validated;
use loro::{Container, LoroList, LoroMap, ValueOrContainer};

use crate::logic::document::schema::{self, AttachmentKey, Fields, MessageKey};
use crate::logic::error::MurmureError;

/// Whether each attachment names a file: a name that is not blank.
pub(crate) fn fits(attachments: &[Attachment]) -> bool {
    attachments
        .iter()
        .all(|attachment| !attachment.name.trim().is_empty())
}

/// Write `attachments` under `message`. A message with none holds no list,
/// as absence reads as none (`MURMURE-018`).
///
/// # Errors
/// [`MurmureError::Crdt`] when Loro refuses a write.
pub(crate) fn write(
    message: &Fields<MessageKey>,
    attachments: &[Attachment],
) -> Result<(), MurmureError> {
    if attachments.is_empty() {
        return Ok(());
    }
    let list = message.insert_container(MessageKey::Attachments, LoroList::new())?;
    for attachment in attachments {
        let entry = Fields::<AttachmentKey>::new(list.push_container(LoroMap::new())?);
        entry.insert(AttachmentKey::Media, attachment.media_ref.as_str())?;
        entry.insert(AttachmentKey::Name, attachment.name.as_str())?;
        entry.insert(AttachmentKey::Type, attachment.media_type.as_str())?;
        // Loro has no unsigned integer; a file past `i64::MAX` bytes is not
        // one the relay accepts, so saturating loses nothing real.
        let size = i64::try_from(attachment.size.get()).unwrap_or(i64::MAX);
        entry.insert(AttachmentKey::Size, size)?;
    }
    Ok(())
}

/// The most attachments one message is read with. A peer writes the list,
/// and each viewer fetches and decodes each picture of a row it shows
/// (`MURMURE-875`, audit `W474`).
pub(crate) const MESSAGE_MAX_ATTACHMENTS: Count<Attachments> = Count::<Attachments>::new(32);

/// The attachments of one message.
pub(crate) enum Attachments {}

impl ambre_core::NarrowCount for Attachments {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Attachments");
}

/// The attachments of one message, in the order they were written. An entry
/// this build cannot read is skipped, and the read stops at
/// [`MESSAGE_MAX_ATTACHMENTS`].
pub(crate) fn read(message: &Fields<MessageKey>) -> Vec<Attachment> {
    let Some(ValueOrContainer::Container(Container::List(list))) =
        message.get(MessageKey::Attachments)
    else {
        return Vec::new();
    };
    let bound = usize::try_from(MESSAGE_MAX_ATTACHMENTS.get()).unwrap_or(usize::MAX);
    let mut attachments = Vec::with_capacity(list.len().min(bound));
    list.for_each(|item| {
        if attachments.len() < bound
            && let Some(entry) = schema::fields_of(item)
            && let Some(attachment) = read_entry(&entry)
        {
            attachments.push(attachment);
        }
    });
    attachments
}

/// One attachment, `None` when a field is absent or unreadable.
fn read_entry(entry: &Fields<AttachmentKey>) -> Option<Attachment> {
    Some(Attachment {
        media_ref: Validated::<ContentHash>::parse(&schema::string(entry, AttachmentKey::Media)?)
            .ok()?,
        name: schema::string(entry, AttachmentKey::Name)?,
        media_type: MediaType::new(schema::string(entry, AttachmentKey::Type)?),
        size: Count::<Octets>::new(schema::unsigned(entry, AttachmentKey::Size)?),
    })
}
