//! The phone surfaces of a document page: the insert button, the pinch chip
//! and the two sheets.

use super::*;

/// What the phone surfaces of a document page read.
pub(crate) struct PhoneSurfaces {
    pub(crate) kind: DocType,
    pub(crate) selection: Signal<ambre_chrome::Selection>,
    pub(crate) sheet: RwSignal<ambre_chrome::PhoneSheet>,
    pub(crate) content: ambre_chrome::PanelContent,
    pub(crate) on_command: Callback<StaticKey<Commands>>,
    pub(crate) tool: RwSignal<ambre_toile::ui::Tool>,
    pub(crate) board: RwSignal<Option<toile_chrome::StyleModel>>,
    pub(crate) prose: ambre_prose::chrome::ProseSignals,
    pub(crate) prose_zoom: RwSignal<ambre_core::Scale<ambre_core::Doc, ambre_core::View>>,
    pub(crate) board_zoom: RwSignal<ambre_core::Scale<ambre_core::Board, ambre_core::View>>,
    pub(crate) quick: Option<Signal<Vec<ambre_chrome::QuickEntry>>>,
}

/// The insert button, the pinch chip, the Insert sheet and the quick sheet
/// of a phone (`CHROME-471` to `CHROME-475`). A caret of Prose holds the
/// focus as a selection does, since the text bar of Prose then shows. The
/// board arms a tool where its creation bar does. Trame shows its zoom in
/// its strip of tabs, so its page shows no pinch chip.
pub(crate) fn phone_surfaces(p: PhoneSurfaces) -> ViewFn {
    let PhoneSurfaces {
        kind,
        selection,
        sheet,
        content,
        on_command,
        tool,
        board,
        prose,
        prose_zoom,
        board_zoom,
        quick,
    } = p;
    // The quick sheet of Prose rises over a selection of cells alone: a
    // caret keeps the text bar.
    let quick_focus = match kind {
        DocType::Prose => ambre_prose::chrome::quick_focus(prose),
        DocType::Toile => toile_chrome::quick_focus(board, selection),
        _ => selection,
    };
    let (run, pinch, focus) = match kind {
        DocType::Toile => (
            toile_chrome::creation_run(tool, Some(on_command)),
            Some(ViewFn::from(
                move || view! { <ambre_chrome::PinchZoom zoom=board_zoom /> },
            )),
            selection,
        ),
        DocType::Prose => (
            on_command,
            Some(ViewFn::from(move || {
                view! {
                    <ambre_prose::chrome::ProseHeadingsButton signals=prose />
                    <ambre_prose::chrome::ProseModeChip signals=prose />
                    <ambre_chrome::PinchZoom zoom=prose_zoom />
                }
            })),
            Signal::derive(move || {
                if prose.caret.with(Option::is_some)
                    || prose.band.with(Option::is_some)
                    || prose.notes.with(|notes| notes.focus.is_some())
                {
                    ambre_chrome::Selection::Held
                } else {
                    selection.get()
                }
            }),
        ),
        DocType::Trame => (on_command, None, selection),
        DocType::Murmure | DocType::Settings => return ViewFn::from(|| ()),
    };
    let head = (kind == DocType::Toile).then(|| toile_chrome::quick_reactions(board, on_command));
    ViewFn::from(move || {
        let head = head.clone();
        view! {
            <ambre_chrome::PhoneInsert
                focus=focus
                panel=sheet
                table=palette_table(kind)
                resolve=palette_icon(kind)
                run=run
                pinch=pinch.clone()
            />
            {quick.map(|entries| view! {
                <ambre_chrome::WriterOnly><ambre_chrome::QuickSheet
                    focus=quick_focus
                    panel=sheet
                    content=content
                    entries=entries
                    on_command=on_command
                    head=head.clone()
                /></ambre_chrome::WriterOnly>
            })}
        }
    })
}
