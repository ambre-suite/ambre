use ambre_prose_form::clip::ClipItem;

use crate::engine::html;
use crate::engine::prose::html_read::read;

/// Whether the paste of `markup` reads a table.
fn reads_a_table(markup: &str) -> bool {
    read(&html::read(markup))
        .iter()
        .any(|item| matches!(item, ClipItem::Table(_)))
}

/// `PROSE-163`, audit `W709`: one cell sixty-four columns wide over two
/// hundred rows of no cell lays out no grid, and reads as its blocks. The
/// same cell over three rows reads as a table.
#[test]
fn a_grid_past_the_paste_cell_bound_is_never_laid_out() {
    let table = |rows: usize| {
        format!(
            "<table><tr><td colspan=\"64\" rowspan=\"0\">x</td></tr>{}</table>",
            "<tr></tr>".repeat(rows)
        )
    };
    assert!(reads_a_table(&table(2)), "a small table lays out");
    let items = read(&html::read(&table(200)));
    assert!(
        !items.iter().any(|item| matches!(item, ClipItem::Table(_))),
        "a grid past the bound was laid out"
    );
    assert!(
        items.iter().any(|item| matches!(item, ClipItem::Block(_))),
        "the cell's text was lost"
    );
}
