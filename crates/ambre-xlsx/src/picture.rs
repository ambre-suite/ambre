//! The pictures of a workbook: their files, each held once.

use ambre_core::index::{Axis, IdxVec};
use ambre_core::{MediaBytes, Payload, PayloadKind};

/// The places of the files in [`Media`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MediaSlot {}

impl Axis for MediaSlot {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("MediaSlot");
}

/// The role of the bytes of a picture file. `Payload<PictureBytes>`.
pub enum PictureBytes {}

impl PayloadKind for PictureBytes {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("PictureBytes");
}

/// A picture of a workbook is stored as a document stores one, and leaves so.
impl ambre_core::Becomes<MediaBytes> for PictureBytes {}
impl ambre_core::Becomes<PictureBytes> for MediaBytes {}

/// The picture files of a workbook. Many pictures may show one file. `None`
/// is a file that is not here: a picture that shows it is dropped, and the
/// report says so.
pub type Media = IdxVec<MediaSlot, Option<Payload<PictureBytes>>>;

/// The files of a workbook on their way in and out of a package.
#[cfg(feature = "codec")]
pub(crate) use parts::{CitedMedia, WrittenMedia};

#[cfg(feature = "codec")]
mod parts {
    use ambre_core::Payload;
    use ambre_core::index::{IdxVec, Pos};

    use super::{Media, MediaSlot, PictureBytes};
    use crate::opc::{OpcError, PartBytes, PartName};

    /// A picture leaves as a part of its package, and comes from one.
    impl ambre_core::Becomes<PartBytes> for PictureBytes {}
    impl ambre_core::Becomes<PictureBytes> for PartBytes {}

    /// The formats of a picture file Ambre stores.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum PictureFormat {
        Png,
        Jpeg,
    }

    impl PictureFormat {
        /// The format the first bytes of a file state. No name is trusted.
        fn of(bytes: &[u8]) -> Option<Self> {
            if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
                Some(Self::Png)
            } else {
                bytes.starts_with(b"\xff\xd8\xff").then_some(Self::Jpeg)
            }
        }

        const fn extension(self) -> &'static str {
            match self {
                Self::Png => "png",
                Self::Jpeg => "jpeg",
            }
        }

        pub(crate) const fn media_type(self) -> &'static str {
            match self {
                Self::Png => "image/png",
                Self::Jpeg => "image/jpeg",
            }
        }
    }

    /// The parts the pictures of a workbook cite, each once. The files are
    /// read last, so a workbook of large pictures still gives its cells.
    #[derive(Default)]
    pub(crate) struct CitedMedia(IdxVec<MediaSlot, PartName>);

    impl CitedMedia {
        /// The place of the file `part` holds.
        pub(crate) fn slot(&mut self, part: PartName) -> Pos<MediaSlot> {
            let held = self.0.iter_enumerated().find(|(_, held)| **held == part);
            match held.map(|(slot, _)| slot) {
                Some(slot) => slot,
                None => self.0.push(part),
            }
        }

        /// The files, each through `read`. One that is missing, that passes a
        /// bound of the package or that is no picture Ambre stores costs
        /// itself, and never the workbook.
        pub(crate) fn read(
            self,
            mut read: impl FnMut(&PartName) -> Result<Option<Payload<PartBytes>>, OpcError>,
        ) -> Media {
            let file = |part| {
                let bytes = read(&part).ok()??;
                PictureFormat::of(bytes.as_bytes())?;
                Some(bytes.into_role())
            };
            self.0.into_iter().map(file).collect()
        }
    }

    /// The parts of the picture files, named before the sheets that cite them.
    #[derive(Default)]
    pub(crate) struct WrittenMedia(IdxVec<MediaSlot, Option<PartName>>);

    impl WrittenMedia {
        /// Add each file of `media` through `add`, in `folder`.
        pub(crate) fn of(
            media: &Media,
            folder: &str,
            mut add: impl FnMut(PartName, PictureFormat, Payload<PartBytes>),
        ) -> Self {
            let numbered = media.iter().zip(1..);
            let part = |(file, number): (&Option<Payload<PictureBytes>>, u32)| {
                let file = file.as_ref()?;
                let format = PictureFormat::of(file.as_bytes())?;
                let name = format!("{folder}/image{number}.{}", format.extension());
                let name = PartName::new(&name)?;
                add(name.clone(), format, file.clone().into_role());
                Some(name)
            };
            Self(numbered.map(part).collect())
        }

        /// The part that holds the file at `slot`.
        pub(crate) fn part(&self, slot: Pos<MediaSlot>) -> Option<&PartName> {
            self.0.get(slot)?.as_ref()
        }
    }
}

/// The unit tests of the pictures of a workbook.
#[cfg(test)]
#[cfg(feature = "codec")]
#[path = "picture_tests.rs"]
mod tests;
