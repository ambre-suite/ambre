//! The content of a message as a view sends it: where it lies, its marks,
//! its mentions and its attachments. The drafts held for a send or a reply
//! sit here too.

use ambre_core::id::{Id, Message, Segment, User};
use ambre_core::index::{Len, Span};
use ambre_core::{Char, Count, Validated};
use ambre_core::{ContentHash, MediaType, Octets};
use ambre_core::{Ms, TimeSpan};

use super::MessageView;

/// Where a message lies: a segment of the channel, or the thread of a root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageAt {
    /// A segment of the channel.
    Segment(Id<Segment>),
    /// The thread document of the root message (the Murmure threads spec).
    Thread(Id<Message>),
}

impl From<Id<Segment>> for MessageAt {
    fn from(segment: Id<Segment>) -> Self {
        Self::Segment(segment)
    }
}

/// What a mention names: one member, or every member of the channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MentionTarget {
    /// One member, by user identifier.
    User(Id<User>),
    /// The channel itself, an `@channel`.
    Channel,
}

/// One mention over the body of a message: what it names, and the run of
/// text that shows it (`MURMURE-100`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mention {
    pub target: MentionTarget,
    /// In chars of the body, as the composer drew the name.
    pub range: Span<Char>,
}

/// How a run of a message body reads (`MURMURE-194`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TextStyle {
    Bold,
    Italic,
    /// A line through the text (`MURMURE-867`).
    Strike,
    /// Inline code: a marker typed in it stays text (`MURMURE-198`).
    Code,
    /// A link to an `http` or `https` address (`MURMURE-561`).
    Link(ambre_core::LinkUrl),
    /// A block of code: its lines, the fences gone. A marker typed in it
    /// stays text (`MURMURE-198`).
    CodeBlock,
    /// A quote: its lines, each with its line break.
    Quote,
    /// A list: one item per line, each with its line break.
    List,
}

/// One style over the body of a message, and the run of text it covers.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StyleMark {
    pub style: TextStyle,
    /// In chars of the body.
    pub range: Span<Char>,
}

/// A message the view hands the engine to send.
///
/// The engine writes each mention as a `mention` mark over its range, and
/// the summary lists what the marks name (`MURMURE-101`). Each style is a
/// mark of its own (`MURMURE-562`). `Debug` prints the length of the body
/// alone, so a log of a send, an edit or a reply carries none of it.
#[derive(Clone, PartialEq, Eq)]
pub struct MessageDraft {
    /// The body, as the author typed it.
    pub text: String,
    /// Who the body names, in the order the author typed them.
    pub mentions: Vec<Mention>,
    /// How its runs read, in text order.
    pub styles: Vec<StyleMark>,
}

impl std::fmt::Debug for MessageDraft {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MessageDraft")
            .field("text", &ambre_core::RedactedChars::of(&self.text))
            .field("mentions", &self.mentions)
            .field("styles", &self.styles)
            .finish()
    }
}

/// A file a message carries: its address, never its bytes (`MURMURE-017`).
/// `Debug` prints the length of the file's name alone.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Attachment {
    pub media_ref: Validated<ContentHash>,
    /// The file's name, as its author's file system gave it.
    pub name: String,
    pub media_type: MediaType,
    pub size: Count<Octets>,
}

impl std::fmt::Debug for Attachment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Attachment")
            .field("media_ref", &self.media_ref)
            .field("name", &ambre_core::RedactedChars::of(&self.name))
            .field("media_type", &self.media_type)
            .field("size", &self.size)
            .finish()
    }
}

/// An image a message carries, decoded off the render thread at the size
/// of its preview (`MURMURE-135`). A still image has one frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// The size of every frame.
    pub size: ambre_core::Size<ambre_core::Px<ambre_core::Image>>,
    /// Each frame in play order, never empty.
    pub frames: Vec<PictureFrame>,
}

/// One frame of a [`Picture`]: non-premultiplied RGBA8, row-major, `width *
/// height * 4` bytes of its size, shown for `delay`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureFrame {
    pub pixels: ambre_core::Payload<ambre_core::RgbaPixels>,
    pub delay: TimeSpan<Ms>,
}

impl Picture {
    /// The bytes its frames hold.
    pub fn bytes(&self) -> Count<Octets> {
        self.frames.iter().map(|f| f.pixels.len()).sum()
    }
}

/// A send the Logic thread holds until its author confirms the `@channel`
/// in it (`MURMURE-231`). The view sends it again, or gives the draft back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldSend {
    pub draft: MessageDraft,
    /// The files the message carries, each already uploaded (`MURMURE-132`).
    pub attachments: Vec<Attachment>,
    /// The thread a reply goes to, `None` for a message of the channel.
    pub reply: Option<HeldReply>,
}

impl HeldSend {
    /// The messages the storage cap refused, as one draft of the channel
    /// (`MURMURE-868`). Their bodies follow in segment order, one line
    /// apart. Each mention and style stays on its words, and every file
    /// comes along.
    pub fn joined(messages: &[MessageView]) -> Self {
        let mut held = Self {
            draft: MessageDraft {
                text: String::new(),
                mentions: Vec::new(),
                styles: Vec::new(),
            },
            attachments: Vec::new(),
            reply: None,
        };
        for message in messages {
            held.push(&message.text, &message.mentions, &message.styles);
            held.attachments.extend(message.attachments.iter().cloned());
        }
        held
    }

    /// This draft, then `next` on the line after (`MURMURE-868`).
    #[must_use]
    pub fn then(mut self, next: &Self) -> Self {
        let draft = &next.draft;
        self.push(&draft.text, &draft.mentions, &draft.styles);
        self.attachments.extend(next.attachments.iter().cloned());
        self
    }

    /// Append one body, a line apart from what the draft holds.
    fn push(&mut self, text: &str, mentions: &[Mention], styles: &[StyleMark]) {
        let draft = &mut self.draft;
        if !draft.text.is_empty() {
            draft.text.push('\n');
        }
        let at = Len::<Char>::of(draft.text.chars().count());
        let moved = |range: Span<Char>| Span::new(range.start + at, range.end + at);
        draft.text.push_str(text);
        draft.mentions.extend(mentions.iter().map(|m| Mention {
            range: moved(m.range),
            ..m.clone()
        }));
        draft.styles.extend(styles.iter().map(|m| StyleMark {
            range: moved(m.range),
            ..m.clone()
        }));
    }
}

/// Where a reply goes besides its thread (`MURMURE-109`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ReplyEcho {
    /// The reply stays in its thread.
    #[default]
    ThreadOnly,
    /// The reply also goes to the channel, as a copy that names its thread.
    AlsoInChannel,
}

/// The thread of a held reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldReply {
    pub root: Id<Message>,
    /// Whether the reply also goes to the channel (`MURMURE-109`).
    pub also_in_channel: ReplyEcho,
}

/// Whether the author of a send confirmed the `@channel` it holds, once
/// the Logic thread asked (`MURMURE-231`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Confirmation {
    #[default]
    Unconfirmed,
    Confirmed,
}
