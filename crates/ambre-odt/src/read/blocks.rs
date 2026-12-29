//! The blocks of the body: paragraphs, headings and lists.

use ambre_core::{Bounded, PrintLength, Pt};
use ambre_docx::WordConstruct;
use ambre_docx::model::{
    Block, HeadingDepth, Inline, ListDepth, ListInstance, ListKind, ListMembership, Paragraph,
    ParagraphRole, WordId,
};
use ambre_docx::report::Outcome;
use ambre_docx::section::is_carrier;

use crate::OdtError;
use crate::read::Pictures;
use crate::read::masters::without_break;
use crate::read::state::{DeclaredDropCap, Family, InlineState, ListLevel, Reader, Scope};
use crate::read::values::decode_name;
use crate::xml::{Element, Ns};

impl Reader {
    /// The blocks under `parent`: a body, a cell, a note, a band or a
    /// section.
    pub(super) fn blocks(
        &mut self,
        parent: &Element,
        scope: &mut Scope,
        pictures: &mut dyn Pictures,
    ) -> Result<Vec<Block>, OdtError> {
        // A cell, a note or a band opens no section.
        let body = self.body.take();
        let mut out = Vec::new();
        let read = self.blocks_into(parent, scope, pictures, &mut out);
        self.body = body;
        read.map(|()| out)
    }

    pub(super) fn blocks_into(
        &mut self,
        parent: &Element,
        scope: &mut Scope,
        pictures: &mut dyn Pictures,
        out: &mut Vec<Block>,
    ) -> Result<(), OdtError> {
        for element in parent.elements() {
            self.built.step()?;
            match (element.ns, element.name()) {
                (Ns::Text, "p" | "h") => {
                    let style = element.attr(Ns::Text, "style-name");
                    let opens = self.open_section(Family::Paragraph, style, out.len());
                    let mut paragraph = self.paragraph(element, scope, pictures)?;
                    if opens {
                        without_break(&mut paragraph);
                    }
                    // A paragraph a writer added to start a section is no text.
                    if !(opens && is_carrier(&paragraph)) {
                        out.push(Block::Paragraph(paragraph));
                    }
                }
                (Ns::Text, "list") => self.list(element, scope, pictures, out)?,
                (Ns::Text, "numbered-paragraph") => {
                    let depth = element
                        .attr(Ns::Text, "level")
                        .and_then(|level| level.parse::<u8>().ok())
                        .unwrap_or(1);
                    let id = self.new_list(false);
                    let mut inner = Scope {
                        list: Some((
                            element.attr(Ns::Text, "style-name").map(str::to_owned),
                            depth,
                            id,
                        )),
                    };
                    self.blocks_into(element, &mut inner, pictures, out)?;
                }
                (Ns::Table, "table") => {
                    let style = element.attr(Ns::Table, "style-name");
                    self.open_section(Family::Table, style, out.len());
                    let table = self.table(element, pictures)?;
                    out.push(Block::Table(table));
                }
                (Ns::Text, "section") => {
                    self.report
                        .record(WordConstruct::Section, Outcome::Approximated);
                    self.blocks_into(element, scope, pictures, out)?;
                }
                (
                    Ns::Text,
                    "table-of-content" | "illustration-index" | "table-index" | "object-index"
                    | "user-index" | "alphabetical-index" | "bibliography",
                ) => {
                    self.report
                        .record(WordConstruct::Field, Outcome::Approximated);
                    if let Some(body) = element.child(Ns::Text, "index-body") {
                        self.blocks_into(body, scope, pictures, out)?;
                    }
                }
                (Ns::Text, "index-title") => self.blocks_into(element, scope, pictures, out)?,
                (Ns::Text, "change") => {
                    // A deletion that removed whole paragraphs.
                    let removed = self.removed(element, pictures)?;
                    out.extend(removed.into_iter().map(Block::Paragraph));
                }
                (Ns::Text, "change-start") => self.start_change(element),
                (Ns::Text, "change-end") => self.insertion = None,
                (Ns::Draw, _) => {
                    let mut inlines = Vec::new();
                    self.drawing(element, pictures, &mut inlines)?;
                    if !inlines.is_empty() {
                        out.push(Block::Paragraph(Paragraph {
                            inlines,
                            ..Paragraph::default()
                        }));
                    }
                }
                (
                    Ns::Text,
                    "tracked-changes"
                    | "sequence-decls"
                    | "variable-decls"
                    | "user-field-decls"
                    | "dde-connection-decls"
                    | "soft-page-break"
                    | "bookmark-end"
                    | "alphabetical-index-auto-mark-file",
                )
                | (Ns::Office, "forms")
                | (Ns::Table, "calculation-settings" | "content-validations")
                | (Ns::Style, _) => {}
                (Ns::Text, "bookmark" | "bookmark-start") => self.bookmark(element),
                (Ns::Office, "scripts" | "event-listeners") => {
                    self.report.record(WordConstruct::Macro, Outcome::Dropped);
                }
                _ => {
                    self.report
                        .record(WordConstruct::UnknownElement, Outcome::Dropped);
                    self.blocks_into(element, scope, pictures, out)?;
                }
            }
        }
        Ok(())
    }

    fn new_list(&mut self, continued: bool) -> WordId<ListInstance> {
        if continued && let Some(id) = self.last_list {
            return id;
        }
        self.next_list = self.next_list.saturating_add(1);
        let id = WordId::new(self.next_list);
        self.last_list = Some(id);
        id
    }

    fn list(
        &mut self,
        element: &Element,
        scope: &Scope,
        pictures: &mut dyn Pictures,
        out: &mut Vec<Block>,
    ) -> Result<(), OdtError> {
        let own = element.attr(Ns::Text, "style-name").map(str::to_owned);
        let inner = match &scope.list {
            Some((style, depth, id)) => {
                (own.or_else(|| style.clone()), depth.saturating_add(1), *id)
            }
            None => {
                let id = match element.attr(Ns::Text, "continue-list") {
                    Some(name) => match self.list_ids.get(name).copied() {
                        Some(id) => {
                            self.last_list = Some(id);
                            id
                        }
                        None => self.new_list(true),
                    },
                    None => {
                        self.new_list(element.attr(Ns::Text, "continue-numbering") == Some("true"))
                    }
                };
                if let Some(name) = element.attr(Ns::Xml, "id") {
                    self.list_ids.insert(name.to_owned(), id);
                }
                (own, 1, id)
            }
        };
        let mut scope = Scope { list: Some(inner) };
        for item in element.elements() {
            if item.is(Ns::Text, "list-item") || item.is(Ns::Text, "list-header") {
                self.blocks_into(item, &mut scope, pictures, out)?;
            }
        }
        Ok(())
    }

    /// The paragraph's place in the list the walk stands in.
    fn membership(&mut self, scope: &Scope, style: Option<&str>) -> Option<ListMembership> {
        let (list_style, depth, id) = scope.list.as_ref()?;
        let list_style = list_style.clone().or_else(|| {
            self.chain(Family::Paragraph, style)
                .into_iter()
                .find_map(|def| def.list_style.clone())
        });
        let level = Bounded::<ListDepth>::saturating_from(i64::from(*depth) - 1);
        let defined = list_style
            .and_then(|name| self.lists.get(&name))
            .and_then(|levels| levels.get(usize::from(level.get())).copied());
        let kind = match defined {
            Some(ListLevel { kind: None, .. }) => return None,
            Some(ListLevel {
                kind: Some(kind),
                exact,
                ..
            }) => {
                if !exact {
                    self.report
                        .record(WordConstruct::ListFormat, Outcome::Approximated);
                }
                kind
            }
            None => ListKind::Bullet,
        };
        Some(ListMembership {
            list: *id,
            level,
            kind,
            // The marker a writer gives a list of none of its own reads as
            // none, as the Word reader reads it (`ambre-spec-prose-import-export.md section 3`).
            marker: ambre_docx::model::MarkerText::own(
                defined.and_then(|level| level.marker),
                kind,
                level,
            ),
        })
    }

    /// The indents the list level of `list` gives its paragraph, as the Word
    /// reader reads them. It sets aside the indents a writer gives a level
    /// that has none of its own.
    fn level_indents(
        &mut self,
        scope: &Scope,
        style: Option<&str>,
        list: &ListMembership,
    ) -> (Option<PrintLength<Pt>>, Option<PrintLength<Pt>>) {
        let Some((list_style, _, _)) = scope.list.as_ref() else {
            return (None, None);
        };
        let list_style = list_style.clone().or_else(|| {
            self.chain(Family::Paragraph, style)
                .into_iter()
                .find_map(|def| def.list_style.clone())
        });
        let Some(level) = list_style
            .and_then(|name| self.lists.get(&name))
            .and_then(|levels| levels.get(usize::from(list.level.get())).copied())
        else {
            return (None, None);
        };
        if ambre_docx::model::is_stepped(list.level, level.indent_left, level.indent_first) {
            (None, None)
        } else {
            (level.indent_left, level.indent_first)
        }
    }

    pub(super) fn paragraph(
        &mut self,
        element: &Element,
        scope: &Scope,
        pictures: &mut dyn Pictures,
    ) -> Result<Paragraph, OdtError> {
        let style = element.attr(Ns::Text, "style-name");
        let named = self.named(Family::Paragraph, style);
        let chain = self.chain(Family::Paragraph, style);
        let role = if element.name() == "h" {
            let level = element
                .attr(Ns::Text, "outline-level")
                .and_then(|level| level.parse::<u8>().ok())
                .unwrap_or(1);
            ParagraphRole::Heading(
                Bounded::<HeadingDepth>::new(level.clamp(1, 9))
                    .unwrap_or(Bounded::<HeadingDepth>::MIN),
            )
        } else if chain.is_empty() {
            // A style the file names and never defines reads by its name,
            // as LibreOffice reads a built-in one.
            style
                .map(|name| decode_name(name).to_lowercase())
                .and_then(|name| ParagraphRole::from_style_name(&name))
                .unwrap_or_default()
        } else {
            chain
                .iter()
                .find_map(|def| {
                    ParagraphRole::from_style_name(&def.name).or_else(|| {
                        def.outline
                            .and_then(Bounded::<HeadingDepth>::new)
                            .map(ParagraphRole::Heading)
                    })
                })
                .unwrap_or_default()
        };
        // A named style the list keeps carries its own alignment: only the
        // automatic styles above it are the paragraph's own.
        let own = chain
            .iter()
            .take_while(|def| named.is_none() || def.automatic);
        let align = own.clone().find_map(|def| def.align);
        // The paragraph's own format: each field from the nearest automatic
        // style that sets it, as the Word reader reads a paragraph's `pPr`.
        // A named style, kept or not, carries its own.
        // The alignment is the paragraph's own field, as the Word reader
        // keeps it.
        let mut format = ambre_docx::model::ParagraphFormat::default();
        for def in chain.iter().take_while(|def| def.automatic) {
            let set = def.format;
            format.indent_left = format.indent_left.or(set.indent_left);
            format.indent_right = format.indent_right.or(set.indent_right);
            format.indent_first = format.indent_first.or(set.indent_first);
            format.space_before = format.space_before.or(set.space_before);
            format.space_after = format.space_after.or(set.space_after);
            format.keep_next = format.keep_next.or(set.keep_next);
            format.keep_lines = format.keep_lines.or(set.keep_lines);
            format.widow_control = format.widow_control.or(set.widow_control);
            format.contextual = format.contextual.or(set.contextual);
            format.line = format.line.or(set.line);
        }
        // A style that declares its stops replaces its parent's.
        let tabs = chain
            .iter()
            .find_map(|def| def.tabs.clone())
            .unwrap_or_default();
        // The nearest style that declares a drop cap gives it.
        let declared = chain.iter().find_map(|def| def.drop_cap.clone());
        let before = chain.iter().find_map(|def| def.break_before);
        let after = chain.iter().find_map(|def| def.break_after);
        // A paragraph's own automatic style is its direct format: its runs
        // take it, as a Word run takes the format set on it. A named style
        // stays off the run, as the Word reader keeps it.
        let base = chain
            .first()
            .filter(|def| def.automatic)
            .map(|def| def.run.clone())
            .unwrap_or_default();
        let drop_cap = match declared {
            Some(DeclaredDropCap::Exact(cap)) => Some(cap),
            Some(DeclaredDropCap::Held(cap)) => {
                self.report
                    .record(WordConstruct::DropCap, Outcome::Approximated);
                Some(cap)
            }
            Some(DeclaredDropCap::Off) | None => None,
        };
        let list = self.membership(scope, style);
        // The list level's indents stand under the paragraph's own.
        if let Some(membership) = &list
            && format.indent_left.is_none()
            && format.indent_first.is_none()
        {
            (format.indent_left, format.indent_first) =
                self.level_indents(scope, style, membership);
        }
        let mut inlines = Vec::new();
        if let Some(kind) = before {
            inlines.push(Inline::Break(kind));
        }
        let mut state = InlineState {
            format: base,
            link: None,
            space: true,
            style: None,
        };
        self.inlines(element, &mut state, pictures, &mut inlines)?;
        if let Some(kind) = after {
            inlines.push(Inline::Break(kind));
        }
        Ok(Paragraph {
            role,
            style: named
                .map(|name| super::values::model_id(&name))
                .map(ambre_core::Redacted::new),
            list,
            align,
            format,
            tabs,
            inlines,
            mark: Default::default(),
            // A frame of OpenDocument is a `draw:frame`, never a paragraph.
            placement: ambre_docx::model::Placement::InFlow,
            drop_cap,
        })
    }
}
