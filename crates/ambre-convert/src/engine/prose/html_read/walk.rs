//! The walk itself: each element entered and left, its text kept, and the
//! block it builds flushed.

use ambre_core::index::Pos;
use ambre_core::{Count, Validated};
use ambre_prose_form::clip::{ClipBlock, ClipKind, ClipRun, ClipValue};
use ambre_prose_form::{
    CodeLang, DroppedElement, FormConstruct, FormOutcome, HeadingLevel, OrderedStyle, TodoMark,
    UnsupportedFeature,
};

use crate::engine::prose::html_read::marks::{
    Change, CssProperty, Declarations, style_marks, tag_marks,
};
use crate::engine::prose::html_read::state::{
    EmptyBlock, Flow, Frame, Open, Opened, ReadBlock, Reader, Step, StyleOrigin, TableTag, Touched,
};
use crate::engine::prose::html_read::tags::skipped_loss;
use crate::engine::prose::html_read::tags::{BLOCKS, KEPT_EMPTY, SKIPPED, TRANSPARENT};
use crate::markup::{HtmlAttr, HtmlData, HtmlNode, HtmlTree, attr};

impl Reader {
    pub(super) fn walk(&mut self, nodes: &HtmlTree) {
        let mut steps = vec![Step::Enter(HtmlTree::DOCUMENT)];
        while let Some(step) = steps.pop() {
            let id = match step {
                Step::Leave => {
                    self.leave();
                    continue;
                }
                Step::Enter(id) => id,
            };
            let Some(node) = nodes.get(id) else {
                continue;
            };
            match &node.data {
                HtmlData::Text(text) => self.text(text),
                // An SVG or a MathML subtree carries no text a paste keeps:
                // the module hands it on as an ignored node.
                HtmlData::Ignored => self.lose_element(DroppedElement::EmbeddedContent),
                HtmlData::Document => {
                    steps.extend(node.children.iter().rev().map(|c| Step::Enter(*c)));
                }
                HtmlData::Element { name, attrs } => {
                    let tag = name.as_str();
                    let style = Declarations::of(attr(attrs, "style").unwrap_or(""));
                    // An event handler is a script the walk never runs
                    // (`PROSE-IO-016`).
                    if attrs.iter().any(|a| a.name.starts_with("on")) {
                        self.lose_element(DroppedElement::Script);
                    }
                    if SKIPPED.contains(&tag) {
                        self.skip(nodes, id);
                        continue;
                    }
                    if style.hidden() {
                        continue;
                    }
                    self.note(tag, attrs);
                    if tag == "img" {
                        self.picture(id, attrs, &style);
                    }
                    // A block that holds blocks is a page's theme, not formatting an
                    // author chose for this text: its style sets no mark.
                    let themed = BLOCKS.contains(&tag)
                        && node.children.iter().any(|child| {
                            nodes.get(*child).is_some_and(|child| {
                                matches!(&child.data, HtmlData::Element { name, .. }
                                    if BLOCKS.contains(&name.as_str()))
                            })
                        });
                    let origin = if themed {
                        StyleOrigin::Theme
                    } else {
                        StyleOrigin::Author
                    };
                    let frame = self.enter(tag, attrs, &style, origin);
                    self.frames.push(frame);
                    steps.push(Step::Leave);
                    steps.extend(node.children.iter().rev().map(|c| Step::Enter(*c)));
                }
            }
        }
    }

    fn lose_element(&mut self, element: DroppedElement) {
        self.losses.dropped(element);
    }

    /// Record what an element the walk reads stands for and the walk cannot
    /// keep. Its text, if any, is kept.
    fn note(&mut self, tag: &str, attrs: &[HtmlAttr]) {
        match tag {
            // A picture lands nowhere in an import. One that names an address
            // is never fetched, so it stays unresolved (`PROSE-IO-023`,
            // `PROSE-IO-054`).
            "img" => self.lose_element(match attr(attrs, "src").map(str::trim) {
                Some(src)
                    if !src.is_empty()
                        && !src
                            .get(..5)
                            .is_some_and(|s| s.eq_ignore_ascii_case("data:")) =>
                {
                    DroppedElement::UnresolvedImage
                }
                _ => DroppedElement::Image,
            }),
            "table" => self.losses.record(
                FormConstruct::Feature(UnsupportedFeature::Table),
                FormOutcome::Approximated,
                Count::new(1),
            ),
            "hr" => self.losses.unsupported(UnsupportedFeature::HorizontalRule),
            "blockquote" => self.lose_element(DroppedElement::BlockQuote),
            "link" => {
                if let Some(loss) = skipped_loss(tag, attrs) {
                    self.lose_element(loss);
                }
            }
            _ if BLOCKS.contains(&tag) || TRANSPARENT.contains(&tag) => {}
            _ => self.lose_element(DroppedElement::Html),
        }
    }

    /// Record the losses of a subtree the walk skips whole, its own stack
    /// held: a head holds the stylesheets and the scripts of a page.
    fn skip(&mut self, nodes: &HtmlTree, root: Pos<HtmlNode>) {
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            let Some(node) = nodes.get(id) else {
                continue;
            };
            if let HtmlData::Element { name, attrs } = &node.data
                && let Some(loss) = skipped_loss(name, attrs)
            {
                self.lose_element(loss);
            }
            stack.extend(node.children.iter().copied());
        }
    }

    fn kind(&self) -> ClipKind {
        self.open
            .last()
            .map_or(ClipKind::Paragraph, |open| open.kind.clone())
    }

    /// The kind a block element opens: its own, or that of the list item or
    /// heading around it. A paragraph inside a list item takes the item's.
    fn block_kind(&self, tag: &str, attrs: &[HtmlAttr], style: &Declarations<'_>) -> ClipKind {
        let heading = match tag {
            "h1" => Some(HeadingLevel::H1),
            "h2" => Some(HeadingLevel::H2),
            "h3" => Some(HeadingLevel::H3),
            "h4" => Some(HeadingLevel::H4),
            "h5" => Some(HeadingLevel::H5),
            "h6" => Some(HeadingLevel::H6),
            _ => None,
        };
        if let Some(level) = heading {
            return ClipKind::Heading(level);
        }
        match tag {
            "li" => {
                if attr(attrs, "role") == Some("checkbox") {
                    return ClipKind::Todo(TodoMark::done_if(
                        attr(attrs, "aria-checked") == Some("true"),
                    ));
                }
                self.lists.last().cloned().unwrap_or(ClipKind::Bullet)
            }
            "pre" => ClipKind::Code(language(attrs)),
            _ => {
                // Word writes a list item as a paragraph carrying `mso-list`.
                let word_item = attr(attrs, "class")
                    .is_some_and(|c| c.starts_with("MsoListParagraph"))
                    || style.names(CssProperty::MsoList);
                if word_item {
                    return ClipKind::Bullet;
                }
                match self.kind() {
                    kind @ (ClipKind::Bullet | ClipKind::Ordered(_) | ClipKind::Todo(_)) => kind,
                    _ => ClipKind::Paragraph,
                }
            }
        }
    }

    fn enter(
        &mut self,
        tag: &str,
        attrs: &[HtmlAttr],
        style: &Declarations<'_>,
        origin: StyleOrigin,
    ) -> Frame {
        let mut frame = Frame::default();
        match tag {
            "br" => {
                if self.pre > 0 {
                    self.push_str("\n");
                } else {
                    // A break outside any block ends a line, and makes no
                    // empty paragraph of its own.
                    // So does the break that ends the line of a picture.
                    let ended = match self.open.last() {
                        None => true,
                        Some(open) => open.touched == Touched::Written && self.ends_on_picture(),
                    };
                    self.flush(if ended {
                        EmptyBlock::Drop
                    } else {
                        EmptyBlock::Keep
                    });
                }
            }
            "hr" => {
                self.flush(EmptyBlock::Drop);
            }
            "ul" | "ol" => {
                self.flush(EmptyBlock::Drop);
                self.lists.push(if tag == "ol" {
                    ClipKind::Ordered(ordered_style(attr(attrs, "type")))
                } else {
                    ClipKind::Bullet
                });
                frame.opened = Opened::List;
            }
            "input" => {
                if attr(attrs, "type").is_some_and(|t| t.eq_ignore_ascii_case("checkbox"))
                    && let Some(open) = self.open.last_mut()
                    && matches!(
                        open.kind,
                        ClipKind::Bullet | ClipKind::Ordered(_) | ClipKind::Todo(_)
                    )
                {
                    open.kind = ClipKind::Todo(TodoMark::done_if(attr(attrs, "checked").is_some()));
                }
            }
            "code" if self.pre > 0 => {
                if let Some(Open {
                    kind: ClipKind::Code(lang),
                    ..
                }) = self.open.last_mut()
                    && lang.is_none()
                {
                    *lang = language(attrs);
                }
            }
            _ if BLOCKS.contains(&tag) => {
                let kind = self.block_kind(tag, attrs, style);
                self.flush(EmptyBlock::Drop);
                self.open.push(Open {
                    kind,
                    empty: if KEPT_EMPTY.contains(&tag) {
                        EmptyBlock::Keep
                    } else {
                        EmptyBlock::Drop
                    },
                    touched: Touched::Untouched,
                });
                frame.opened = Opened::Block;
                if tag == "pre" {
                    self.pre += 1;
                    frame.opened = Opened::Pre;
                }
            }
            _ => {}
        }
        let element = match tag {
            "table" => TableTag::Table,
            "tr" => TableTag::Row,
            "td" | "th" => TableTag::Cell,
            _ => TableTag::Other,
        };
        frame.table = self.enter_table(element, attrs);
        let flow = if self.pre > 0 {
            Flow::Pre
        } else {
            Flow::Normal
        };
        let mut changes = tag_marks(tag, attrs, flow);
        if origin == StyleOrigin::Author {
            changes.extend(style_marks(style));
        }
        for change in changes {
            let (key, previous) = match change {
                Change::Set(key, value) => (key, self.marks.insert(key.key(), value)),
                Change::Clear(key) => (key, self.marks.remove(key.as_str())),
            };
            frame.restore.push((key, previous));
        }
        if !frame.restore.is_empty() {
            self.rebuild();
        }
        frame
    }

    fn leave(&mut self) {
        let Some(frame) = self.frames.pop() else {
            return;
        };
        if !frame.restore.is_empty() {
            for (key, previous) in frame.restore.into_iter().rev() {
                match previous {
                    Some(value) => self.marks.insert(key.key(), value),
                    None => self.marks.remove(key.as_str()),
                };
            }
            self.rebuild();
        }
        if frame.opened == Opened::List {
            self.lists.pop();
        }
        if frame.opened == Opened::Pre {
            self.pre = self.pre.saturating_sub(1);
        }
        if matches!(frame.opened, Opened::Block | Opened::Pre) {
            let keep = match self.open.last() {
                Some(open) if open.touched == Touched::Untouched => open.empty,
                _ => EmptyBlock::Drop,
            };
            let wrote = self.flush(keep);
            let touched = self
                .open
                .pop()
                .is_some_and(|o| o.touched == Touched::Written)
                || wrote;
            if touched && let Some(parent) = self.open.last_mut() {
                parent.touched = Touched::Written;
            }
        }
        self.leave_table(frame.table);
    }

    /// The place the next block the walk writes takes.
    pub(super) fn next_block(&self) -> Pos<ReadBlock> {
        Pos::<ReadBlock>::from_usize(self.blocks.len())
    }

    fn rebuild(&mut self) {
        self.current = self
            .marks
            .iter()
            .map(|(key, value)| (key.clone(), ClipValue::Text(value.clone())))
            .collect();
    }

    fn push_str(&mut self, text: &str) {
        match self.runs.last_mut() {
            Some(run) if run.marks == self.current => run.text.push_str(text),
            _ => self.runs.push(ClipRun {
                text: text.to_owned(),
                marks: self.current.clone(),
            }),
        }
    }

    fn ends_blank(&self) -> bool {
        self.runs
            .iter()
            .rev()
            .find_map(|run| run.text.chars().next_back())
            .is_none_or(|last| last == ' ')
    }

    /// Text outside a `pre` collapses its white space as a browser lays it
    /// out. Inside one it is kept, tabs included (`PROSE-IO-195`). No other control character lands.
    fn text(&mut self, text: &str) {
        let mut buffer = String::new();
        let mut blank = self.ends_blank();
        for c in text.chars() {
            if self.pre > 0 {
                if matches!(c, '\n' | '\t') || !c.is_control() {
                    buffer.push(c);
                }
            } else if c.is_ascii_whitespace() {
                if !blank {
                    buffer.push(' ');
                    blank = true;
                }
            } else if !c.is_control() {
                buffer.push(c);
                blank = false;
            }
        }
        if !buffer.is_empty() {
            self.push_str(&buffer);
        }
    }

    /// Close the block being written. A block with no text is kept only when
    /// `empty` says an element asked for it. Answers whether one landed.
    /// Trailing spaces go, the no-break one Word writes into an empty
    /// paragraph included. A code loses one line end alone, which a browser
    /// does not draw: the empty lines over it are lines of the code.
    pub(super) fn flush(&mut self, empty: EmptyBlock) -> bool {
        let code = matches!(self.kind(), ClipKind::Code(_));
        if code
            && let Some(run) = self.runs.last_mut()
            && run.text.ends_with('\n')
        {
            run.text.pop();
        }
        while let Some(run) = self.runs.last_mut() {
            let trimmed = if code {
                run.text.as_str()
            } else {
                run.text.trim_end_matches([' ', '\u{a0}'])
            };
            run.text.truncate(trimmed.len());
            if !run.text.is_empty() {
                break;
            }
            self.runs.pop();
        }
        if self.runs.is_empty() && empty == EmptyBlock::Drop {
            return false;
        }
        let runs = std::mem::take(&mut self.runs);
        self.write(ClipBlock {
            kind: self.kind(),
            runs,
        });
        self.write_pictures();
        true
    }

    /// Write `block` after the last one.
    pub(super) fn write(&mut self, block: ClipBlock) {
        self.blocks.push(block);
        self.nesting.push(Count::of(self.lists.len()));
        if let Some(open) = self.open.last_mut() {
            open.touched = Touched::Written;
        }
    }
}

/// The language a code block names through a `language-` or `lang-` class.
fn language(attrs: &[HtmlAttr]) -> Option<Validated<CodeLang>> {
    attr(attrs, "class")
        .into_iter()
        .flat_map(str::split_ascii_whitespace)
        .find_map(|class| {
            class
                .strip_prefix("language-")
                .or_else(|| class.strip_prefix("lang-"))
        })
        .and_then(|lang| {
            Validated::<CodeLang>::parse(
                lang.chars()
                    .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '+' | '#'))
                    .take(32)
                    .collect::<String>(),
            )
            .ok()
        })
}

fn ordered_style(kind: Option<&str>) -> OrderedStyle {
    match kind {
        Some("a") => OrderedStyle::LowerAlpha,
        Some("A") => OrderedStyle::UpperAlpha,
        Some("i") => OrderedStyle::LowerRoman,
        Some("I") => OrderedStyle::UpperRoman,
        _ => OrderedStyle::Decimal,
    }
}
