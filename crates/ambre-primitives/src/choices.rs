//! The second half of the command gate (`ARCH-153`). It refuses a value a
//! command carries that no control builds. It refuses an event no view reads.
//!
//! A view that builds `ToileCommand::CreateElement` for a rectangle satisfies
//! `ARCH-148`, and the triangle stays out of reach. The driver records each
//! value of each enum a command reaches, and where the code builds it
//! (`driver/src/choices.rs`). This module joins the two per application: the
//! list styles Prose offers give no list style to Toile. The chrome and the
//! launcher serve every application.
//!
//! A command that `ambre-commands.tsv` excuses asks for no value.
//!
//! A line of that file excuses a value or an event. It names the value after
//! its application, `toile ShapeKind::Line`, and an event alone,
//! `ToileEvent::Moved`. `toile ClipValue::*` names an enum no view builds at
//! all. The causes are those of a command, and a third one:
//!
//!   * `engine`: the Logic side builds the value, or the page owes nothing to
//!     the event;
//!   * `story`: an open story builds the control or the view;
//!   * `apart`: two applications share the type and this one has no use for
//!     the value. The view of another application must build it.
//!
//! What the gate does not see stands in `ambre-spec-testing.md` section 2.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::commands::{COMMANDS, Cause, Excuse, ROADMAP};
use crate::records::Records;

/// The application whose views send a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Application {
    Murmure,
    Prose,
    Toile,
    Trame,
}

impl Application {
    /// The four applications, in the order of their names.
    pub const ALL: [Self; 4] = [Self::Murmure, Self::Prose, Self::Toile, Self::Trame];

    /// The application of a command type.
    fn of_command(owner: &str) -> Option<Self> {
        match owner {
            "MurmureCommand" | "SpaceCommand" => Some(Self::Murmure),
            "ProseCommand" | "FindCommand" | "SpellingCommand" | "StyleCommand" => {
                Some(Self::Prose)
            }
            "ToileCommand" => Some(Self::Toile),
            "TrameCommand" => Some(Self::Trame),
            _ => None,
        }
    }

    /// The application a word names, as the driver and an id write it.
    pub fn of_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|app| app.to_string() == word)
    }

    /// The application whose crate holds a file.
    pub fn of_path(path: &str) -> Option<Self> {
        let (name, _) = path.strip_prefix("crates/ambre-")?.split_once('/')?;
        Self::of_word(name)
    }
}

/// The word the driver and a line of the file write.
impl fmt::Display for Application {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Murmure => "murmure",
            Self::Prose => "prose",
            Self::Toile => "toile",
            Self::Trame => "trame",
        })
    }
}

/// Where the driver read an expression or an arm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Page {
    /// Code no view holds: an engine, a message module, a shared crate.
    NoView,
    /// The launcher and the chrome, which every application mounts.
    Shared,
    /// The view of one application.
    Of(Application),
}

impl Page {
    fn parse(word: &str) -> Self {
        match Application::of_word(word) {
            Some(app) => Self::Of(app),
            None if word == "shared" => Self::Shared,
            None => Self::NoView,
        }
    }
}

/// The event types the driver reads. A type no unit declares fails closed.
const EVENTS: &[&str] = &[
    "MurmureEvent",
    "ProseEvent",
    "ToileEvent",
    "TrameEvent",
    "UiEvent",
];

/// The pages whose code builds each value.
type Pages<'a> = BTreeMap<&'a str, BTreeSet<Page>>;

/// What the gate holds to a view.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Subject {
    /// A value a command of the application carries, which a control builds.
    Value(Application),
    /// An event, which any view reads.
    Event,
}

/// One value or one event, and the pages whose code builds or reads it.
struct Asked<'a> {
    subject: Subject,
    /// The value or the event, as a refusal and a line name it.
    name: String,
    /// The place of the command or of the event.
    at: &'a str,
    pages: BTreeSet<Page>,
}

impl Asked<'_> {
    /// Whether a view the user of the subject sees builds or reads it.
    fn is_reached(&self) -> bool {
        self.pages.iter().any(|page| match (page, self.subject) {
            (Page::NoView, _) => false,
            (Page::Shared, _) | (Page::Of(_), Subject::Event) => true,
            (Page::Of(app), Subject::Value(asked)) => *app == asked,
        })
    }

    /// Whether the cause of a line holds. An `engine` line of an event needs
    /// no proof: it says the page owes the event nothing.
    fn explains(&self, cause: &Cause) -> bool {
        match cause {
            Cause::Engine => self.subject == Subject::Event || self.pages.contains(&Page::NoView),
            Cause::Apart => self.pages.iter().any(|page| matches!(page, Page::Of(_))),
            Cause::Story(_) => true,
        }
    }
}

/// The defects of the values and the events against the lines that name
/// them. `excused` names the commands a line of the file excuses.
pub fn judge(
    records: &Records,
    listed: &BTreeMap<String, Excuse>,
    excused: &BTreeSet<&str>,
    open: &BTreeSet<&str>,
) -> Vec<String> {
    let mut problems = Vec::new();
    let mut used = BTreeSet::new();
    for asked in values(records, excused, &mut problems)
        .into_iter()
        .chain(events(records, &mut problems))
    {
        let whole = asked
            .name
            .rsplit_once("::")
            .map(|(owner, _)| format!("{owner}::*"));
        let line = listed
            .get_key_value(&asked.name)
            .or_else(|| listed.get_key_value(&whole?));
        if let Some((name, _)) = line {
            used.insert(name.as_str());
        }
        problems.extend(refusal(&asked, line.map(|(_, excuse)| excuse), open));
    }
    for (name, excuse) in listed {
        if !used.contains(name.as_str()) {
            problems.push(format!(
                "{COMMANDS}:{} names no value a sent command carries and no event: {name}. \
                 Remove it",
                excuse.line
            ));
        }
    }
    problems
}

/// Why one value or one event is refused.
fn refusal(asked: &Asked<'_>, line: Option<&Excuse>, open: &BTreeSet<&str>) -> Option<String> {
    let Asked { name, at, .. } = asked;
    let (verb, remedy) = match asked.subject {
        Subject::Value(_) => ("builds", "Give the user a control that sends it"),
        Subject::Event => ("reads", "Show the user what it says"),
    };
    let Some(Excuse { line, cause, .. }) = line else {
        return (!asked.is_reached()).then(|| {
            format!(
                "{at}: no view, no chrome and no launcher code {verb} {name}. {remedy}, remove \
                 it, or add a line to {COMMANDS}"
            )
        });
    };
    if asked.is_reached() {
        return Some(format!(
            "{COMMANDS}:{line}: a view {verb} {name}, so the line is stale. Remove it, or name \
             each other value of the type"
        ));
    }
    match cause {
        Cause::Story(story) if !open.contains(story.as_str()) => Some(format!(
            "{COMMANDS}:{line}: {name} waits for {story:?}, and no open row of {ROADMAP} carries \
             that name"
        )),
        _ if asked.explains(cause) => None,
        Cause::Apart => Some(format!(
            "{COMMANDS}:{line}: no view of another application {verb} {name}, so its cause is \
             not `apart`"
        )),
        _ => Some(format!(
            "{COMMANDS}:{line}: no code of the Logic side {verb} {name}, so its cause is not \
             `engine`"
        )),
    }
}

/// Each value a command no line excuses carries, by application.
fn values<'a>(
    records: &'a Records,
    excused: &BTreeSet<&str>,
    problems: &mut Vec<String>,
) -> Vec<Asked<'a>> {
    let pages = controls(records);
    let mut carried: BTreeMap<(Application, &str), &str> = BTreeMap::new();
    let mut read = BTreeSet::new();
    for (value, at) in facts(records, "choice") {
        let Some((value, command)) = value.split_once(' ') else {
            continue;
        };
        let owner = command.split("::").next().unwrap_or_default();
        let Some(app) = Application::of_command(owner) else {
            continue;
        };
        read.insert(app);
        if !excused.contains(command) {
            carried.entry((app, value)).or_insert(at);
        }
    }
    for app in Application::ALL.iter().filter(|app| !read.contains(app)) {
        problems.push(format!(
            "no compile gives a value a command of {app} carries, so the gate fails closed"
        ));
    }
    carried
        .into_iter()
        .map(|((app, value), at)| Asked {
            subject: Subject::Value(app),
            name: format!("{app} {value}"),
            at,
            pages: pages.get(value).cloned().unwrap_or_default(),
        })
        .collect()
}

/// The pages that build each value. A page builds one by an expression, or by
/// the use of a function or a constant that holds it. It also builds one from
/// another value a page builds.
fn controls(records: &Records) -> Pages<'_> {
    let mut pages = Pages::new();
    for (built, _) in facts(records, "choice-built") {
        if let Some((value, page)) = built.split_once(' ') {
            pages.entry(value).or_default().insert(Page::parse(page));
        }
    }
    let mut users = Pages::new();
    for (used, _) in facts(records, "choice-used") {
        if let Some((holder, page)) = used.rsplit_once(' ') {
            users.entry(holder).or_default().insert(Page::parse(page));
        }
    }
    for (held, _) in facts(records, "choice-held") {
        if let Some((value, holder)) = held.split_once(' ') {
            let built = pages.entry(value).or_default();
            built.insert(Page::NoView);
            built.extend(users.get(holder).into_iter().flatten());
        }
    }
    // A call that gives the default of a type builds the default variant.
    let mut fallbacks = Pages::new();
    for (given, _) in facts(records, "choice-fallback") {
        if let Some((owner, page)) = given.split_once(' ') {
            fallbacks
                .entry(owner)
                .or_default()
                .insert(Page::parse(page));
        }
    }
    for (value, _) in facts(records, "choice-default") {
        let owner = value.split("::").next().unwrap_or_default();
        if let Some(given) = fallbacks.get(owner) {
            pages.entry(value).or_default().extend(given);
        }
    }
    // An arm that turns a value into another passes the control on. Each turn
    // of the loop adds a page, so it ends.
    let arms: Vec<Vec<&str>> = facts(records, "choice-mapped")
        .map(|(arm, _)| arm.split_whitespace().collect())
        .collect();
    loop {
        let mut grew = false;
        for arm in &arms {
            let [value, page, from @ ..] = arm.as_slice() else {
                continue;
            };
            let sent = from.iter().all(|value| {
                pages
                    .get(value)
                    .is_some_and(|built| built.iter().any(|page| *page != Page::NoView))
            });
            let page = Page::parse(page);
            if page != Page::NoView && sent {
                grew |= pages.entry(value).or_default().insert(page);
            }
        }
        if !grew {
            return pages;
        }
    }
}

/// Each event the page receives.
fn events<'a>(records: &'a Records, problems: &mut Vec<String>) -> Vec<Asked<'a>> {
    let mut read = Pages::new();
    for (event, _) in facts(records, "event-read") {
        if let Some((event, page)) = event.split_once(' ') {
            read.entry(event).or_default().insert(Page::parse(page));
        }
    }
    let declared: BTreeMap<&str, &str> = facts(records, "event").collect();
    for name in EVENTS {
        if !declared
            .keys()
            .any(|event| event.split("::").next() == Some(*name))
        {
            problems.push(format!(
                "no compile declares {name}, so the gate reads none of its variants, and fails \
                 closed"
            ));
        }
    }
    declared
        .into_iter()
        .map(|(event, at)| Asked {
            subject: Subject::Event,
            name: event.to_owned(),
            at,
            pages: read.get(event).cloned().unwrap_or_default(),
        })
        .collect()
}

/// The value and the place of each fact of a name.
fn facts<'a>(records: &'a Records, name: &'static str) -> impl Iterator<Item = (&'a str, &'a str)> {
    records
        .facts
        .iter()
        .filter(move |(fact, _, _)| fact == name)
        .map(|(_, value, at)| (value.as_str(), at.as_str()))
}

#[cfg(test)]
#[path = "choices_tests.rs"]
mod tests;
