//! The text beside a picture: the commands that set it, and what a file or a
//! copy that holds it writes (`features/ambre-spec-prose-images.md section 3`).

use ambre_core::{AltText, Caption, ContentHash, Validated};
use ambre_prose_form::IrImageWrap;
use loro::{LoroValue, TreeID};

use super::ProseState;
use super::document::{self, AttrKey};
use super::outcome::{ProseOutcome, block_id};
use crate::message::{DisplaySize, ImageAlign, ImageWrap, ProseRefusal};

/// The word that puts the text beside a picture, on its key.
fn side_word() -> (AttrKey, LoroValue) {
    let word = document::picture::WrapWord::Side;
    let word = ambre_core::crdt::CrdtName::as_str(word);
    (AttrKey::ImageWrap, word.into())
}

impl ProseState {
    /// Store where the text runs around the picture. Alone is the absent key
    /// (`PROSE-186`). A centred picture leaves no side to the text, so it goes
    /// to the left in the same step (`PROSE-FEAT-542`).
    pub(super) fn set_image_wrap(&mut self, id: &TreeID, wrap: ImageWrap) -> ProseOutcome {
        let Some(record) = self.image_record(id) else {
            return ProseOutcome::refused(ProseRefusal::NotAPicture(block_id(*id)));
        };
        match wrap {
            ImageWrap::Side => {
                let side = side_word();
                let left = (
                    AttrKey::ImageAlign,
                    LoroValue::I64(i64::from(ImageAlign::Left.byte())),
                );
                if record.align == ImageAlign::Center {
                    self.write_attrs(id, &[side, left])
                } else {
                    self.write_attrs(id, &[side])
                }
            }
            ImageWrap::Alone => {
                let tree = document::blocks(&self.doc);
                let attrs = document::node_of(&tree, id).and_then(|node| document::attrs_at(&node));
                if let Some(attrs) = attrs.filter(|attrs| attrs.contains(AttrKey::ImageWrap))
                    && let Err(e) = attrs.delete(AttrKey::ImageWrap)
                {
                    return Self::err_write(e);
                }
                self.commit_with(Vec::new())
            }
        }
    }

    /// Store the distance between the picture and the text beside it, and
    /// nothing else (`PROSE-187`).
    pub(super) fn set_image_distance(
        &mut self,
        id: &TreeID,
        distance: ambre_core::PrintLength<ambre_core::Pt>,
    ) -> ProseOutcome {
        if self.image_record(id).is_none() {
            return ProseOutcome::refused(ProseRefusal::NotAPicture(block_id(*id)));
        }
        if !document::picture::admits_distance(distance) {
            return ProseOutcome::refused(ProseRefusal::PictureDistance);
        }
        self.write_attrs(
            id,
            &[(
                AttrKey::ImageDistance,
                LoroValue::Double(f64::from(distance.get())),
            )],
        )
    }

    /// Write a picture an import carries, its texts and alignment with it.
    /// The commit is the import's own.
    pub(super) fn write_imported_image(
        &mut self,
        parent_id: Option<TreeID>,
        after_id: Option<TreeID>,
        address: &Validated<ContentHash>,
        (alt, caption): (&Validated<AltText>, &Validated<Caption>),
        size: DisplaySize,
        (align, wrap): (ImageAlign, IrImageWrap),
    ) -> Result<TreeID, ProseOutcome> {
        let id = self.write_image(parent_id, after_id, address, alt, size)?;
        let tree = document::blocks(&self.doc);
        let attrs = document::node_of(&tree, &id).and_then(|node| document::attrs_at(&node));
        let written = attrs.map(|attrs| {
            attrs
                .insert(AttrKey::ImageCaption, LoroValue::from(caption.as_str()))
                .and_then(|()| {
                    attrs.insert(AttrKey::ImageAlign, LoroValue::I64(i64::from(align.byte())))
                })
                .and_then(|()| match wrap {
                    IrImageWrap::Beside(distance) => {
                        let distance = document::picture::held_distance(distance);
                        let points = LoroValue::Double(f64::from(distance.get()));
                        attrs.insert(AttrKey::ImageWrap, side_word().1)?;
                        attrs.insert(AttrKey::ImageDistance, points)
                    }
                    IrImageWrap::Alone | IrImageWrap::Unknown => Ok(()),
                })
        });
        match written {
            Some(Ok(())) => Ok(id),
            Some(Err(e)) => Err(Self::err_write(e)),
            None => Err(Self::err_write(document::WriteError::Refused(
                document::RefusalCause::AttrMapRefused,
            ))),
        }
    }
}
