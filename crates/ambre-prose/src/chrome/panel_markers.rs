//! The marker menus of the lists row of the context panel. Each opens from the
//! arrow beside a list button. It offers a library of bullets or numberings,
//! the markers the document already draws, and the entry that ends the list.

use ambre_chrome::Show;
use ambre_chrome::commands::{Reach, Reading};
use leptos::prelude::*;

use crate::message::{ListEdit, ParagraphKind, SelectionValues};
use crate::ui::panel::{self, TextValue};

/// Which marker menu of the lists row.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MarkerMenu {
    Bullets,
    Numbers,
}

/// The bullets the bullet menu offers.
const BULLETS: [char; 15] = [
    '\u{2022}', '\u{25e6}', '\u{25aa}', '\u{25ab}', '\u{2013}', '\u{27a2}', '\u{2794}', '\u{2713}',
    '\u{2717}', '\u{2756}', '\u{25c6}', '\u{25c7}', '\u{2605}', '\u{2610}', '\u{276f}',
];

/// The numberings the numbering menu offers: the style of the number, and
/// the characters before and after it.
const NUMBERINGS: [(crate::message::OrderedStyle, crate::message::ListMarker); 12] = {
    use crate::message::ListMarker as M;
    use crate::message::OrderedStyle::{Decimal, LowerAlpha, LowerRoman, UpperAlpha, UpperRoman};
    [
        (
            Decimal,
            M {
                before: None,
                after: Some('.'),
            },
        ),
        (
            Decimal,
            M {
                before: None,
                after: Some(')'),
            },
        ),
        (
            Decimal,
            M {
                before: Some('('),
                after: Some(')'),
            },
        ),
        (
            Decimal,
            M {
                before: None,
                after: Some('-'),
            },
        ),
        (
            UpperRoman,
            M {
                before: None,
                after: Some('.'),
            },
        ),
        (
            UpperAlpha,
            M {
                before: None,
                after: Some('.'),
            },
        ),
        (
            LowerAlpha,
            M {
                before: None,
                after: Some('.'),
            },
        ),
        (
            LowerAlpha,
            M {
                before: None,
                after: Some(')'),
            },
        ),
        (
            LowerRoman,
            M {
                before: None,
                after: Some('.'),
            },
        ),
        (
            UpperAlpha,
            M {
                before: None,
                after: Some(')'),
            },
        ),
        (
            LowerAlpha,
            M {
                before: Some('('),
                after: Some(')'),
            },
        ),
        (
            LowerRoman,
            M {
                before: Some('('),
                after: Some(')'),
            },
        ),
    ]
};

/// `n`, from one to three, in an ordered style.
fn spelled_small(style: crate::message::OrderedStyle, n: usize) -> &'static str {
    use crate::message::OrderedStyle::{Decimal, LowerAlpha, LowerRoman, UpperAlpha, UpperRoman};
    let table: [&str; 3] = match style {
        Decimal => ["1", "2", "3"],
        LowerAlpha => ["a", "b", "c"],
        UpperAlpha => ["A", "B", "C"],
        LowerRoman => ["i", "ii", "iii"],
        UpperRoman => ["I", "II", "III"],
    };
    table.get(n).copied().unwrap_or("1")
}

/// The arrow beside a list button and the menu it opens. The menu holds the
/// library of markers, those the document already draws, and the entry that
/// turns the list off. The bullet menu also takes any other character. The marker the
/// selection reads wears the ring.
pub(super) fn marker_menu(
    menu: MarkerMenu,
    values: Memo<SelectionValues>,
    write: impl Fn(TextValue) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    use crate::message::{ListMarker, ListStyle};
    let open = RwSignal::new(ambre_chrome::Openness::Closed);
    let root_ref = NodeRef::<leptos::html::Span>::new();
    let popover_ref = NodeRef::<leptos::html::Div>::new();
    ambre_chrome::popover_behaviour(open, root_ref, popover_ref);
    let current = move || {
        values.with(|v| match (v.kind, v.list_marker) {
            (Reading::Uniform(Some(ParagraphKind::List(style))), Reading::Uniform(marker)) => {
                Some((style, marker))
            }
            _ => None,
        })
    };
    let pick = move |value: TextValue| {
        write(value);
        open.set(ambre_chrome::Openness::Closed);
    };
    let bullet_tile = move |glyph: char| {
        let on = move || {
            let held = match current() {
                Some((ListStyle::Bullet, marker)) => {
                    marker.and_then(|m| m.before).unwrap_or('\u{2022}')
                }
                _ => return "false",
            };
            if held == glyph { "true" } else { "false" }
        };
        let marker = ListMarker {
            before: Some(glyph),
            after: None,
        };
        view! {
            <button
                r#type="button"
                class="tile"
                aria-label=glyph.to_string()
                title=glyph.to_string()
                aria-pressed=on
                on:mousedown=move |ev| ev.prevent_default()
                on:click=move |_| pick(TextValue::List(ListEdit::On { style: ListStyle::Bullet, marker: Some(marker) }))
            >{glyph.to_string()}</button>
        }
    };
    let number_tile = move |(style, marker): (crate::message::OrderedStyle, ListMarker)| {
        let spell = move |n: usize| {
            let mut text = String::new();
            text.extend(marker.before);
            text.push_str(spelled_small(style, n));
            text.extend(marker.after);
            text
        };
        let on = move || match current() {
            Some((ListStyle::Ordered(held), held_marker)) => {
                let held_marker = held_marker.unwrap_or(ListMarker {
                    before: None,
                    after: Some('.'),
                });
                if held == style && held_marker == marker {
                    "true"
                } else {
                    "false"
                }
            }
            _ => "false",
        };
        let lines = (0..3)
            .map(|n| view! { <span class="line">{spell(n)}<i></i></span> })
            .collect_view();
        view! {
            <button
                r#type="button"
                class="tile"
                aria-label=spell(0)
                aria-pressed=on
                on:mousedown=move |ev| ev.prevent_default()
                on:click=move |_| pick(TextValue::List(ListEdit::On { style: ListStyle::Ordered(style), marker: Some(marker) }))
            >{lines}</button>
        }
    };
    let (label, numbered) = match menu {
        MarkerMenu::Bullets => (ambre_commands::tr!("Bullet"), false),
        MarkerMenu::Numbers => (ambre_commands::tr!("Numbering"), true),
    };
    let body = move || {
        if numbered {
            let library = NUMBERINGS.into_iter().map(number_tile).collect_view();
            let used = values.with(|v| v.used_numberings.clone());
            let held = (!used.is_empty()).then(|| {
                let tiles = used.into_iter().map(number_tile).collect_view();
                view! {
                    <h6>{ambre_commands::tr!("In this document")}</h6>
                    <div class="tiles numbers">{tiles}</div>
                }
            });
            view! {
                <h6>{ambre_commands::tr!("Library")}</h6>
                <div class="tiles numbers">{library}</div>
                {held}
                <button
                    r#type="button"
                    class="none"
                    on:mousedown=move |ev| ev.prevent_default()
                    on:click=move |_| pick(TextValue::List(ListEdit::Off))
                >{ambre_commands::tr!("No numbering")}</button>
            }
            .into_any()
        } else {
            let library = BULLETS.into_iter().map(bullet_tile).collect_view();
            let used = values.with(|v| v.used_bullets.clone());
            let held = (!used.is_empty()).then(|| {
                let tiles = used
                    .into_iter()
                    .filter_map(|m| m.before)
                    .map(bullet_tile)
                    .collect_view();
                view! {
                    <h6>{ambre_commands::tr!("In this document")}</h6>
                    <div class="tiles">{tiles}</div>
                }
            });
            view! {
                <h6>{ambre_commands::tr!("Library")}</h6>
                <div class="tiles">{library}</div>
                {held}
                <label class="other">
                    {ambre_commands::tr!("Another character")}
                    <input
                        type="text"
                        maxlength="2"
                        placeholder="\u{2731}"
                        on:change=move |ev| {
                            if let Some(glyph) = event_target_value(&ev).trim().chars().next() {
                                let marker = ListMarker { before: Some(glyph), after: None };
                                pick(TextValue::List(ListEdit::On {
                                    style: ListStyle::Bullet,
                                    marker: Some(marker),
                                }));
                            }
                        }
                    />
                </label>
                <button
                    r#type="button"
                    class="none"
                    on:mousedown=move |ev| ev.prevent_default()
                    on:click=move |_| pick(TextValue::List(ListEdit::Off))
                >{ambre_commands::tr!("No bullet")}</button>
            }
            .into_any()
        }
    };
    view! {
        <span class="ambre-list-menu" node_ref=root_ref>
            <ambre_chrome::IconButton
                icon=icondata::LuChevronDown
                label=label.to_string()
                expanded=Some(Signal::from(open))
                reach=Some(Reach::Property(panel::KIND))
                class="ambre-list-arrow"
                on_press=Callback::new(move |()| open.update(|o| *o = o.toggled()))
            />
            <Show when=move || open.get() == ambre_chrome::Openness::Open fallback=|| ()>
                <div class="ambre-color-popover ambre-list-popover" node_ref=popover_ref>
                    {body}
                </div>
            </Show>
        </span>
    }
}
