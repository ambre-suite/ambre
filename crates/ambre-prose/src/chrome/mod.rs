//! The Prose chrome: the DOM beside the page, never a canvas overlay
//! (`PROSE-UI-050`, `PROSE-UI-052`). It renders what the Prose view published
//! and hands every action back to it: the DOM holds no command channel.

/// The frame, the menu and the panel section of a header and a footer.
mod bands;
/// The text and the hint of a footnote, and the notes with no number.
mod notes;
/// The words and the frames drawn over the canvas.
mod overlay;
pub use notes::{ProseNoteTip, ProseNoteTipProps};
/// The case button of the Text section.
mod case_menu;
/// The sections of a table in the context panel: Cell, Rows and columns, Table.
mod cell_bar;
/// The files dropped on the page.
mod file_drop;
pub use bands::{ProseBandFrame, ProseBandFrameProps, band_entries};
/// The controls of a section, and its name over the page.
mod section;
pub use section::{ProseSectionNames, ProseSectionNamesProps, break_entries};
/// The handle beside a block.
mod block_handle;
pub use block_handle::{ProseBlockHandle, ProseBlockHandleProps};
/// The name over each code block, and the list of languages.
mod code_names;
/// The find panel of the page, and the command each of its asks becomes.
mod find;
/// The command handler: what each command id of the page means.
mod handler;
/// The context menu of the page, built for the shell to render.
mod menu;
/// The toast each interop event of the page raises.
mod notify;
/// The sections of the context panel the page writes.
mod panel;
/// The alignment field of the context panel.
mod panel_align;
/// The section of a table of contents in the context panel.
mod panel_contents;
/// The choices of the drop cap field of the context panel.
mod panel_drop_cap;
/// The focus the context panel takes when it opens.
mod panel_focus;
/// The Format source section of the context panel.
mod panel_format_source;
/// The lengths the context panel's fields take, in centimetres or inches.
mod panel_lengths;
/// The row of the lists and of the indent steps of the context panel.
mod panel_lists;
/// The marker menus of the lists row of the context panel.
mod panel_markers;
/// The line spacing and the folded settings of a paragraph in the context panel.
mod panel_more;
/// The Page section of the context panel.
mod panel_page;
/// The section of the selected picture in the context panel.
mod panel_picture;
pub use code_names::{
    CodeList, ProseCodeList, ProseCodeListProps, ProseCodeNames, ProseCodeNamesProps,
};
/// The edit view of a style in the context panel.
mod panel_style_edit;
/// The Style and the Styles sections of the context panel.
mod panel_styles;
/// The sections of a table in the context panel.
mod panel_table;
/// The phone text bar that rests on the on-screen keyboard.
mod text_bar;
pub use cell_bar::{quick_entries, quick_focus};
pub use file_drop::{DroppedFiles, dragged_picture, drop_command};
pub use handler::ProseHandler;
pub use menu::{
    MenuKind, MenuSelection, cell_entries, context_entries, note_entries, page_entries,
};
pub use notify::{notify_event, offer_undo};
pub use panel::prose_panel;
pub use panel_contents::{ProseContentsHint, ProseContentsHintProps};
pub use text_bar::ProseTextBar;
/// The Review view of the context panel.
mod review;
/// The signals the chrome and the shell share with the view.
mod signals;
pub use signals::{History, ProseSignals};
/// The suggestion popover.
mod annotations;
pub use annotations::{ProseSuggestionPopover, ProseSuggestionPopoverProps};
/// The format bar, the mode chip, and the glyph of each command.
mod format_bar;
pub use format_bar::{ProseFormatBar, ProseFormatBarProps};
pub use format_bar::{ProseGoChip, ProseGoChipProps};
pub use format_bar::{ProseModeChip, ProseModeChipProps};
pub use format_bar::{creation_mode, icon_of, page_access, zoom_foot};
/// The slash menu under the caret.
mod slash;
pub use slash::{ProseSlashMenu, ProseSlashMenuProps};
/// The ruler above the page and its handles.
mod ruler;
pub use ruler::{ProseRuler, ProseRulerProps};
/// The headings list beside the canvas, and its button on a phone.
mod headings;
pub use headings::{HeadingsColumn, ProseHeadingsButton, ProseHeadingsButtonProps};
pub use headings::{ProseHeadingsToggle, ProseHeadingsToggleProps};
/// The scroll bar over the right edge of the canvas.
mod scroll_bar;
pub use scroll_bar::{BAR_WIDTH, ProseScrollBar, ProseScrollBarProps};
/// The label that names the page in view, at the bottom right of the canvas.
mod page_label;
pub use page_label::{ProsePageLabel, ProsePageLabelProps};

/// The count of a selection, in the heads that show it.
mod selected_count;
pub use selected_count::menu_count;
/// The picker of a cross reference.
mod ref_picker;
pub use ref_picker::{ProseRefPicker, ProseRefPickerProps};
/// The picker of a special character.
mod sign_picker;
pub use sign_picker::{ProseSignPicker, ProseSignPickerProps};
/// The size picker of a new table.
mod table_picker;
pub use table_picker::{ProseTablePicker, ProseTablePickerProps, table_entry};
