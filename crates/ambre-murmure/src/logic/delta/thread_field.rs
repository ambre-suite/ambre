//! The `thread` field of a message: what it holds, what it takes, and the two
//! writes another member may make to it (`ambre-spec-op-authorship.md`).

use super::authorship::{is_root, sole_message};
use crate::logic::document::schema::{self, Fields, MessageKey, Root};
use ambre_core::crdt::CrdtName;
use ambre_core::id::{Document, Id, Message};
use loro::json::{JsonOpContent, MapOp};
use loro::{Container, ContainerID, ContainerType, Index, LoroDoc, LoroValue, ValueOrContainer};

/// What a message's `thread` field holds, as the check reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ThreadField {
    /// No thread is named yet.
    Unset,
    /// The thread document the field names.
    Names(Id<Document>),
    /// A value no reader takes for a document. It is set, so it takes no
    /// other.
    Unreadable,
}

impl ThreadField {
    /// The field as `stored` holds it, `None` for an absent one.
    pub(super) fn read(stored: Option<String>) -> Self {
        stored.map_or(Self::Unset, |stored| {
            Id::<Document>::parse_str(&stored).map_or(Self::Unreadable, Self::Names)
        })
    }

    /// Whether the field takes `thread`: an absent field takes any, and a
    /// set one the same again (`MURMURE-108`).
    pub(super) fn takes(self, thread: Id<Document>) -> bool {
        match self {
            Self::Unset => true,
            Self::Names(set) => set == thread,
            Self::Unreadable => false,
        }
    }
}

/// The `thread` field `segment` holds for the message `key` names, unset
/// when it holds no such message or no thread. The check of a thread asks
/// [`author_in`] first, so an identifier held twice never reaches here.
pub(super) fn thread_in(segment: &LoroDoc, key: Id<Message>) -> ThreadField {
    ThreadField::read(
        sole_message(segment, key).and_then(|map| schema::string(&map, MessageKey::Thread)),
    )
}

/// Whether a message of the segment `doc` names `thread` in its `thread`
/// field.
pub(super) fn names_thread(doc: &LoroDoc, thread: Id<Document>) -> bool {
    let Some(list) = schema::held_root_list(doc, Root::Messages) else {
        return false;
    };
    let wanted = thread.to_string();
    (0..list.len()).any(|index| match list.get(index) {
        Some(ValueOrContainer::Container(Container::Map(map))) => {
            schema::string(&Fields::<MessageKey>::new(map), MessageKey::Thread).as_deref()
                == Some(wanted.as_str())
        }
        _ => false,
    })
}

/// Whether a write to another author's message sets its `thread` field to a
/// thread document, where `current` is what the field holds. An absent field
/// takes one, and a set one takes the same again (`MURMURE-108`).
///
/// The verdict reads the field as the receiver holds it. A member who sets a
/// first value thus refuses every other one, the relay's included. The relay
/// links one document per root (`SRV-214`), so only one value is due.
pub(super) fn thread_set(content: &JsonOpContent, current: Option<ThreadField>) -> bool {
    let JsonOpContent::Map(MapOp::Insert {
        key,
        value: LoroValue::String(value),
    }) = content
    else {
        return false;
    };
    let Some(current) = current else {
        return false;
    };
    MessageKey::parse(key) == Some(MessageKey::Thread)
        && Id::<Document>::parse_str(value).is_ok_and(|thread| current.takes(thread))
}

/// Whether a write to another author's message sets its link receipt while
/// its `thread` field is absent, as the receiver holds it (`MURMURE-733`).
/// The delta that sets the field thus carries the receipt, and no later
/// delta of another member replaces it.
pub(super) fn receipt_set(content: &JsonOpContent, current: Option<ThreadField>) -> bool {
    let JsonOpContent::Map(MapOp::Insert {
        key,
        value: LoroValue::String(value),
    }) = content
    else {
        return false;
    };
    current == Some(ThreadField::Unset)
        && MessageKey::parse(key) == Some(MessageKey::Receipt)
        && ambre_core::FixedBytes::<ambre_core::Signature>::from_hex(value).is_ok()
}

/// The `thread` field of `id` when it is a message map of `doc`, `None` for
/// any other container.
pub(crate) fn thread_field(doc: &LoroDoc, id: &ContainerID) -> Option<ThreadField> {
    let path = doc.get_path_to_container(id)?;
    let [(list, _), (_, Index::Seq(_))] = path.as_slice() else {
        return None;
    };
    if !is_root(list, Root::Messages, ContainerType::List) {
        return None;
    }
    let Some(Container::Map(map)) = doc.get_container(id.clone()) else {
        return None;
    };
    Some(ThreadField::read(schema::string(
        &Fields::new(map),
        MessageKey::Thread,
    )))
}
