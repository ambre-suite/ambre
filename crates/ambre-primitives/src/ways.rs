//! The ways in to each feature, one page per application (`ARCH-154`).
//!
//! A command table gives each command a name, its keys and a home. The home is
//! where the command belongs, and no proof that a control stands there. So the
//! driver records each place of the page code that names a command
//! (`driver/src/ways.rs`). The map says what the user sees there: a menu, a
//! button, or nothing.
//!
//! A line of the map holds a place, what stands there and its name. The place
//! is the start of `file#item`, and the longest line wins. A place no line
//! names is refused, and so is a line that names no place.
//!
//! Some controls name no command: the `+` of the sheet tabs sends its own. Such
//! a line starts with the id of the command, or with `home` and a region that a
//! shared bar fills. Its fourth field names the code of the control, which must
//! exist. With `nothing` it names an entry that is no feature, a row that tells
//! the user to wait, and the page leaves it out.
//!
//! The palette names the home of a command as the place to find it (`CHROME-008`).
//! So a command its home does not show is refused, unless a `gap` line names the
//! command and says why. A `gap` line whose command its home now shows is refused
//! too. A line that starts with `in` and a region names a menu of that region.
//!
//! The pages are generated, so a page that differs is refused.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::allowlist::LineNo;
use crate::choices::Application;
use crate::records::Records;

/// The map of the places, relative to the workspace root.
pub const MAP: &str = "specs/1-Foundations/ambre-ways-in.tsv";

/// The header line, the first line of the map that is not a comment.
const HEADER: &str = "place\tkind\tname\tcode";

/// The mark the driver writes between two parts of a fact.
const MARK: &str = " | ";

/// The table the command palette lists, in each application.
const PALETTE_TABLE: &str = "COMMANDS";

/// The page of one application, relative to the workspace root.
pub fn page_path(app: Application) -> String {
    let folder = match app {
        Application::Prose => "4-Prose",
        Application::Toile => "3-Toile",
        Application::Trame => "2-Trame",
        Application::Murmure => "5-Murmure",
    };
    format!("specs/{folder}/ambre-{app}-ways-in.md")
}

/// What a place of the page code shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Menu,
    Button,
    /// The code runs a command, or lists some for another end.
    Nothing,
    /// The home of the command does not show it, for the reason the line gives.
    Gap,
}

/// One line of the map.
#[derive(Debug)]
struct Line<'a> {
    number: LineNo,
    start: &'a str,
    kind: Kind,
    /// The name the user gives the menu or the bar.
    name: &'a str,
    /// The code of a control that names no command.
    code: Option<&'a str>,
}

impl Line<'_> {
    /// Whether the line starts with a place of the code, and not with the id of
    /// a command or with a region.
    fn names_a_place(&self) -> bool {
        self.code.is_none() && self.kind != Kind::Gap && !self.start.starts_with(PART_OF)
    }
}

/// A menu or a button that shows a feature, with its name.
type Shown<'a> = BTreeSet<(Kind, &'a str)>;

/// One feature of an application, and each way in to it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Feature<'a> {
    title: &'a str,
    shown: Shown<'a>,
    keys: Vec<String>,
    palette: Listing,
}

/// The word the map puts before a region to name one of its menus.
const PART_OF: &str = "in ";

/// The name of the region a table writes as `home`, as the palette tags it.
fn region(home: &str) -> &'static str {
    match home {
        "StatusBar" => "Status bar",
        "ContextPanel" => "Context panel",
        "CreationBar" => "Creation bar",
        "ContextMenu" => "Context menu",
        "AmbreMenu" => "Ambre menu",
        "AvatarMenu" => "Avatar menu",
        _ => "",
    }
}

/// Whether `home` shows a command: the region itself, or a menu of it.
fn home_shows(home: &str, shown: &Shown<'_>, lines: &[Line<'_>]) -> bool {
    shown.iter().any(|(_, name)| {
        *name == region(home)
            || lines
                .iter()
                .any(|l| l.start.strip_prefix(PART_OF) == Some(home) && l.name == *name)
    })
}

/// Whether the command palette lists a feature.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Listing {
    Listed,
    Absent,
}

/// The names of the menus, or of the bars, that show a feature.
fn named(shown: &Shown<'_>, kind: Kind) -> String {
    let names: Vec<&str> = shown
        .iter()
        .filter(|(k, _)| *k == kind)
        .map(|(_, name)| *name)
        .collect();
    names.join(", ")
}

impl Feature<'_> {
    /// The ways in, each in one word group.
    fn ways(&self) -> Vec<String> {
        let mut ways: Vec<String> = self
            .shown
            .iter()
            .map(|(_, name)| (*name).to_owned())
            .collect();
        if !self.keys.is_empty() {
            ways.push(self.keys.join(", "));
        }
        if self.palette == Listing::Listed {
            ways.push("Command palette".to_owned());
        }
        ways
    }
}

/// The pages of the four applications, and the defects of the map.
pub struct Judgement {
    pub pages: BTreeMap<String, String>,
    pub problems: Vec<String>,
}

/// Joins the facts to the map. `read` gives the text of a workspace file.
pub fn judge(records: &Records, read: &dyn Fn(&str) -> Option<String>) -> Judgement {
    let mut problems = Vec::new();
    let text = read(MAP).unwrap_or_else(|| {
        problems.push(format!("cannot read {MAP}"));
        String::new()
    });
    let lines = parse(&text, &mut problems);
    let shown = places(records, &lines, &mut problems);
    for (_, table, at) in records
        .facts
        .iter()
        .filter(|(name, ..)| name == "way-unread")
    {
        problems.push(format!(
            "{at}: the compiler does not read an entry of {table}"
        ));
    }
    let mut said = BTreeSet::new();
    let mut gaps = BTreeSet::new();
    let mut pages = BTreeMap::new();
    for app in Application::ALL {
        let features = features(records, app, &lines, &shown, &mut said);
        problems.extend(home_defects(records, app, &lines, &shown, &mut gaps));
        if features.is_empty() {
            problems.push(format!(
                "no compile gives a command table of {app}, so the gate fails closed"
            ));
        }
        let values = entries(records, "way-property", app)
            .map(|(_, id, title, _)| Feature {
                title,
                shown: shown.get(&(app, id)).cloned().unwrap_or_default(),
                keys: Vec::new(),
                palette: Listing::Absent,
            })
            .collect();
        pages.insert(page_path(app), page(app, &features, &values));
    }
    problems.extend(hand_defects(&lines, &said, read));
    problems.extend(
        lines
            .iter()
            .filter(|line| line.kind == Kind::Gap && !gaps.contains(&line.number))
            .map(|line| {
                format!(
                    "{MAP}:{}: the home of {} shows it, or no palette lists it. Remove the line",
                    line.number, line.start
                )
            }),
    );
    for (path, page) in &pages {
        if read(path).as_ref() != Some(page) {
            problems.push(format!("{path} is stale. Run `just ways-in-write`"));
        }
    }
    Judgement { pages, problems }
}

/// The features of the command tables of one application. `said` takes the
/// number of each line that adds a control the code does not name.
fn features<'a>(
    records: &'a Records,
    app: Application,
    lines: &[Line<'a>],
    shown: &BTreeMap<(Application, &'a str), Shown<'a>>,
    said: &mut BTreeSet<LineNo>,
) -> BTreeSet<Feature<'a>> {
    let mut features = BTreeSet::new();
    for (table, id, title, rest) in entries(records, "way-command", app) {
        let mut seen = shown.get(&(app, id)).cloned().unwrap_or_default();
        let home = rest.first().copied().unwrap_or_default();
        for line in lines.iter().filter(|line| line.code.is_some()) {
            let bar = line.start.strip_prefix("home ") == Some(home);
            if (bar || line.start == id) && (seen.insert((line.kind, line.name)) || bar) {
                said.insert(line.number);
            }
        }
        if seen.iter().any(|(kind, _)| *kind == Kind::Nothing) {
            continue;
        }
        features.insert(Feature {
            title,
            shown: seen,
            keys: rest.iter().skip(1).map(|chord| keys(chord)).collect(),
            palette: match table {
                PALETTE_TABLE => Listing::Listed,
                _ => Listing::Absent,
            },
        });
    }
    features
}

/// The commands the palette sends to a home that does not show them. `gaps`
/// takes the number of each line that says why one is so.
fn home_defects<'a>(
    records: &'a Records,
    app: Application,
    lines: &[Line<'a>],
    shown: &BTreeMap<(Application, &'a str), Shown<'a>>,
    gaps: &mut BTreeSet<LineNo>,
) -> Vec<String> {
    let mut problems = Vec::new();
    for (table, id, title, rest) in entries(records, "way-command", app) {
        let home = rest.first().copied().unwrap_or_default();
        let mut seen = shown.get(&(app, id)).cloned().unwrap_or_default();
        let bar = |line: &&Line<'_>| line.start.strip_prefix("home ") == Some(home);
        let own = lines.iter().filter(|line| line.code.is_some());
        seen.extend(
            own.filter(|l| l.start == id || bar(l))
                .map(|l| (l.kind, l.name)),
        );
        if table != PALETTE_TABLE || home_shows(home, &seen, lines) {
            continue;
        }
        match lines.iter().find(|l| l.kind == Kind::Gap && l.start == id) {
            Some(line) => {
                gaps.insert(line.number);
            }
            None => problems.push(format!(
                "the palette of {app} says {title:?} ({id}) is in the {}, which does not show it",
                region(home)
            )),
        }
    }
    problems
}

/// The defects of the lines that name the code of a control.
fn hand_defects(
    lines: &[Line<'_>],
    said: &BTreeSet<LineNo>,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<String> {
    let mut problems = Vec::new();
    for Line {
        number,
        start,
        code,
        ..
    } in lines
    {
        let Some(code) = code else {
            continue;
        };
        if !said.contains(number) {
            problems.push(format!(
                "{MAP}:{number}: no command table holds {start}, or the code names the command by \
                 now. Remove the line"
            ));
        }
        let (file, item) = code.split_once('#').unwrap_or((code, ""));
        let text = read(file).unwrap_or_default();
        if !["(", "<"]
            .iter()
            .any(|end| text.contains(&format!("fn {item}{end}")))
        {
            problems.push(format!("{MAP}:{number}: no function {item:?} in {file:?}"));
        }
    }
    problems
}

/// Each entry of the tables of one application: the table, the id, the title,
/// then the home and the keys.
fn entries<'a>(
    records: &'a Records,
    fact: &'static str,
    app: Application,
) -> impl Iterator<Item = (&'a str, &'a str, &'a str, Vec<&'a str>)> {
    records
        .facts
        .iter()
        .filter(move |(name, _, at)| name == fact && Application::of_path(at) == Some(app))
        .filter_map(|(_, value, _)| {
            let mut parts = value.split(MARK);
            Some((parts.next()?, parts.next()?, parts.next()?, parts.collect()))
        })
}

/// The menus and the bars that show each id, by application. A place of the
/// launcher serves the application its id names.
fn places<'a>(
    records: &'a Records,
    lines: &[Line<'a>],
    problems: &mut Vec<String>,
) -> BTreeMap<(Application, &'a str), Shown<'a>> {
    let mut shown: BTreeMap<(Application, &str), Shown<'_>> = BTreeMap::new();
    let mut used = BTreeSet::new();
    let mut unknown = BTreeSet::new();
    for (_, value, _) in records
        .facts
        .iter()
        .filter(|(name, ..)| name == "way-shown")
    {
        let Some((id, place)) = value.split_once(MARK) else {
            continue;
        };
        let line = lines
            .iter()
            .filter(|line| line.names_a_place() && place.starts_with(line.start))
            .max_by_key(|line| line.start.len());
        let Some(line) = line else {
            unknown.insert(place);
            continue;
        };
        used.insert(line.number);
        let app = Application::of_path(place)
            .or_else(|| Application::of_word(id.split('.').next().unwrap_or_default()));
        if let (Some(app), true) = (app, line.kind != Kind::Nothing) {
            shown
                .entry((app, id))
                .or_default()
                .insert((line.kind, line.name));
        }
    }
    problems.extend(unknown.into_iter().map(|place| {
        format!(
            "{place} names a command, and no line of {MAP} says what the user sees there. Add \
             one: `menu` or `button` with its name, or `nothing` with the reason"
        )
    }));
    for line in lines
        .iter()
        .filter(|line| line.names_a_place() && !used.contains(&line.number))
    {
        problems.push(format!(
            "{MAP}:{}: no code at {} names a command. Remove the line",
            line.number, line.start
        ));
    }
    shown
}

/// `Ctrl+Shift+Z` for `5 Char z`, as the page draws the chord. The driver
/// writes the bits of the modifiers, the key and what it holds.
fn keys(chord: &str) -> String {
    if let Some((first, then)) = chord.split_once(" then ") {
        return format!("{} then {}", keys(first), keys(then));
    }
    if let Some(word) = chord.strip_prefix("slash ") {
        return format!("/{}", word.to_lowercase());
    }
    let mut parts = chord.splitn(3, ' ');
    let bits: u64 = parts
        .next()
        .and_then(|bits| bits.parse().ok())
        .unwrap_or_default();
    let key = parts.next().unwrap_or_default();
    let held = parts.next().unwrap_or_default();
    let mut said = String::new();
    for (bit, name) in [(1, "Ctrl+"), (2, "Alt+"), (4, "Shift+")] {
        if bits & bit != 0 {
            said.push_str(name);
        }
    }
    match key {
        "Char" => said.push_str(&held.to_uppercase()),
        "F" => said.push_str(held),
        "Escape" => said.push_str("Esc"),
        "Delete" => said.push_str("Del"),
        "ContextMenu" => said.push_str("Menu"),
        other => said.push_str(other.strip_prefix("Arrow").unwrap_or(other)),
    }
    said
}

/// The lines of the map, and the defects of its format.
fn parse<'a>(text: &'a str, problems: &mut Vec<String>) -> Vec<Line<'a>> {
    let mut found: Vec<Line<'_>> = Vec::new();
    let mut lines = text
        .lines()
        .enumerate()
        .map(|(i, line)| (LineNo::new(i + 1), line))
        .filter(|(_, line)| !line.starts_with('#') && !line.trim().is_empty());
    if lines.next().map(|(_, line)| line) != Some(HEADER) {
        problems.push(format!("{MAP}: the header must read {HEADER:?}"));
    }
    for (number, line) in lines {
        let fields: Vec<&str> = line.split('\t').map(str::trim).collect();
        let (start, kind, name, code) = match fields.as_slice() {
            [start, kind, name] => (*start, *kind, *name, None),
            [start, kind, name, code] => (*start, *kind, *name, Some(*code)),
            _ => {
                problems.push(format!(
                    "{MAP}:{number}: {} fields, want {HEADER:?}",
                    fields.len()
                ));
                continue;
            }
        };
        let kind = match kind {
            "menu" => Kind::Menu,
            "button" => Kind::Button,
            "nothing" => Kind::Nothing,
            "gap" => Kind::Gap,
            other => {
                problems.push(format!(
                    "{MAP}:{number}: {other:?} is none of `menu`, `button`, `nothing` and `gap`"
                ));
                continue;
            }
        };
        if start.is_empty() || name.is_empty() {
            problems.push(format!("{MAP}:{number}: the place or the name is empty"));
            continue;
        }
        // Two bars may show one command, and a region may hold several menus,
        // each by a line of its own. A place and a gap take one line.
        let line = Line {
            number,
            start,
            kind,
            name,
            code,
        };
        let same = |other: &Line<'_>| {
            other.start == start
                && (other.name == name
                    || other.names_a_place() && line.names_a_place()
                    || other.kind == Kind::Gap && kind == Kind::Gap)
        };
        if found.iter().any(same) {
            problems.push(format!("{MAP}:{number}: a second line for {start}"));
            continue;
        }
        found.push(line);
    }
    found
}

/// One row of a Markdown table.
struct Row<'a>(&'a [&'a str]);

impl fmt::Display for Row<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for cell in self.0 {
            write!(f, "| {} ", cell.replace('|', "\\|"))?;
        }
        f.write_str("|\n")
    }
}

/// The page of one application.
fn page(
    app: Application,
    features: &BTreeSet<Feature<'_>>,
    values: &BTreeSet<Feature<'_>>,
) -> String {
    let one: Vec<_> = features.iter().filter(|f| f.ways().len() == 1).collect();
    let unseen: Vec<_> = features
        .iter()
        .filter(|f| f.shown.is_empty() && f.ways().len() > 1)
        .collect();
    let name = format!("{app}").to_uppercase();
    let mut out = format!(
        "# AMBRE -- THE WAYS IN TO {name}\n\n\
         **Type:** Inventory (generated)\n\n\
         > Where a user finds each feature: the menu, the button, the keys, the palette. The\n\
         > features with one way in come first, as a user misses them most.\n\n\
         **Do not edit this file.** Run `just ways-in-write`.\n\n\
         * {} features: {} with one way in, {} more that no menu and no button shows.\n\
         * The command palette opens with `Ctrl+K`, or from the search field.\n\
         * What the pointer does on the page itself is in the SURFACE section of each feature\n  \
         document.\n",
        features.len(),
        one.len(),
        unseen.len(),
    );
    out.push_str("\n## 1. One way in\n\n");
    if one.is_empty() {
        out.push_str("None.\n");
    } else {
        out.push_str("| Feature | The one way |\n| :--- | :--- |\n");
        for feature in &one {
            out.push_str(&Row(&[feature.title, &feature.ways().join(", ")]).to_string());
        }
    }
    out.push_str("\n## 2. The keys and the palette, no control\n\n");
    if unseen.is_empty() {
        out.push_str("None.\n");
    } else {
        out.push_str("| Feature | Keys |\n| :--- | :--- |\n");
        for feature in &unseen {
            out.push_str(&Row(&[feature.title, &feature.keys.join(", ")]).to_string());
        }
    }
    out.push_str(
        "\n## 3. Every feature\n\n\
         | Feature | Menu | Button | Keys | Palette |\n| :--- | :--- | :--- | :--- | :--- |\n",
    );
    for feature in features {
        let palette = match feature.palette {
            Listing::Listed => "yes",
            Listing::Absent => "no",
        };
        let row = [
            feature.title,
            &named(&feature.shown, Kind::Menu),
            &named(&feature.shown, Kind::Button),
            &feature.keys.join(", "),
            palette,
        ];
        out.push_str(&Row(&row).to_string());
    }
    if !values.is_empty() {
        out.push_str(
            "\n## 4. What a control sets\n\n\
             The palette lists none of these values.\n\n\
             | Value | Where |\n| :--- | :--- |\n",
        );
        for value in values {
            let place = match value.ways().join(", ") {
                none if none.is_empty() => "nowhere".to_owned(),
                place => place,
            };
            out.push_str(&Row(&[value.title, &place]).to_string());
        }
    }
    out
}

#[cfg(test)]
#[path = "ways_tests.rs"]
mod tests;
