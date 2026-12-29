//! The alignment field of the context panel: the side of the text of a
//! paragraph, or the place of the selected picture.

use ambre_chrome::commands::Reading;
use ambre_chrome::{Choice, Field, Segmented};
use leptos::prelude::*;

use super::ProseSignals;
use super::panel::{Pick, picked, prop};
use super::panel_style_edit::{Inheritable, inherited, set_line};
use crate::message::{Align, ParagraphStyle, SelectionValues, StyleId};
use crate::ui::panel::{self, TextValue};

/// One joined group, the chosen side on the soft accent (`CHROME-495`).
///
/// With a picture selected it shows and writes the alignment of the picture
/// (`PROSE-UI-494`, `PROSE-UI-495`). Justify names no place for a box, so it
/// goes (`PROSE-UI-498`). The edit view of a style keeps the field for the
/// style.
pub(super) fn alignment_field(
    signals: ProseSignals,
    editing: Memo<Option<StyleId>>,
    values: Memo<SelectionValues>,
    on_write: Callback<TextValue>,
) -> impl IntoView {
    let picture = Memo::new(move |_| match editing.get() {
        Some(_) => None,
        None => signals.toolbar.with(|bar| bar.picture),
    });
    let on_picture = Memo::new(move |_| picture.with(Option::is_some));
    move || {
        let mut choices = vec![
            Choice {
                value: Pick::Align(Align::Left),
                label: ambre_commands::tr!("Align left"),
                icon: Some(icondata::LuAlignLeft),
            },
            Choice {
                value: Pick::Align(Align::Center),
                label: ambre_commands::tr!("Centre"),
                icon: Some(icondata::LuAlignCenter),
            },
            Choice {
                value: Pick::Align(Align::Right),
                label: ambre_commands::tr!("Align right"),
                icon: Some(icondata::LuAlignRight),
            },
        ];
        let of_text = !on_picture.get();
        if of_text {
            choices.push(Choice {
                value: Pick::Align(Align::Justify),
                label: ambre_commands::tr!("Justify"),
                icon: Some(icondata::LuAlignJustify),
            });
        }
        view! {
            <Field
                label=ambre_commands::tr!("Alignment")
                from=inherited(signals, editing, Inheritable::Align)
            >
                <div class="ambre-prose-align">
                    <Segmented
                        property=prop(panel::ALIGN)
                        choices=choices
                        value=Signal::derive(move || match picture.get() {
                            Some(picture) => picture.align.map_or(Reading::Mixed, |align| {
                                Reading::Uniform(Pick::Align(align.of_text()))
                            }),
                            None => picked(values.with(|v| v.align), Pick::Align),
                        })
                        on_write=Callback::new(move |a| {
                            let Pick::Align(align) = a else { return };
                            on_write.run(match picture.get_untracked() {
                                Some(picture) => TextValue::Picture(picture, align),
                                None => TextValue::Paragraph(ParagraphStyle {
                                    align: Some(align),
                                    ..ParagraphStyle::default()
                                }),
                            });
                        })
                    />
                </div>
                {of_text.then(|| {
                    set_line(signals, editing, Inheritable::Align, ambre_commands::words!("Alignment"))
                })}
            </Field>
        }
    }
}
