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

use crate::commands::{COMMANDS, Cause, Excuse, ROADMAP};
use crate::records::Records;

/// Each command type, with the application whose views send it.
const APPLICATIONS: &[(&str, &str)] = &[
    ("MurmureCommand", "murmure"),
    ("ProseCommand", "prose"),
    ("SpaceCommand", "murmure"),
    ("ToileCommand", "toile"),
    ("TrameCommand", "trame"),
];

/// The event types the driver reads. A type no unit declares fails closed.
const EVENTS: &[&str] = &[
    "MurmureEvent",
    "ProseEvent",
    "ToileEvent",
    "TrameEvent",
    "UiEvent",
];

/// The page the driver gives to code no view holds.
const NO_VIEW: &str = "none";

/// The page of the launcher and the chrome, which every application mounts.
const SHARED: &str = "shared";

/// The pages whose code builds each value. [`NO_VIEW`] is one of them, so an
/// `engine` line can be checked.
type Pages<'a> = BTreeMap<&'a str, BTreeSet<&'a str>>;

/// What the gate asks one line for.
struct Asked<'a> {
    /// The value or the event, as a refusal names it.
    name: String,
    /// The place of the command or of the event.
    at: &'a str,
    /// What a view does with it.
    verb: &'static str,
    /// What answers a refusal first.
    remedy: &'static str,
    /// Whether a view of the application does it.
    reached: bool,
    /// Whether the Logic side builds it. An event asks for no proof.
    engine: bool,
    /// Whether the view of another application does it.
    elsewhere: bool,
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
    let Asked { name, at, verb, .. } = asked;
    let Some(Excuse { line, cause, .. }) = line else {
        return (!asked.reached).then(|| {
            format!(
                "{at}: no view, no chrome and no launcher code {verb} {name}. {}, remove it, or \
                 add a line to {COMMANDS}",
                asked.remedy
            )
        });
    };
    if asked.reached {
        return Some(format!(
            "{COMMANDS}:{line}: a view {verb} {name}, so the line is stale. Remove it, or name \
             each other value of the type"
        ));
    }
    match cause {
        Cause::Engine if !asked.engine => Some(format!(
            "{COMMANDS}:{line}: no code of the Logic side {verb} {name}, so its cause is not \
             `engine`"
        )),
        Cause::Apart if !asked.elsewhere => Some(format!(
            "{COMMANDS}:{line}: no view of another application {verb} {name}, so its cause is \
             not `apart`"
        )),
        Cause::Story(story) if !open.contains(story.as_str()) => Some(format!(
            "{COMMANDS}:{line}: {name} waits for {story:?}, and no open row of {ROADMAP} carries \
             that name"
        )),
        _ => None,
    }
}

/// Each value a command no line excuses carries, by application.
fn values<'a>(
    records: &'a Records,
    excused: &BTreeSet<&str>,
    problems: &mut Vec<String>,
) -> Vec<Asked<'a>> {
    let pages = controls(records);
    let mut carried: BTreeMap<(&str, &str), &str> = BTreeMap::new();
    let mut read = BTreeSet::new();
    for (value, at) in facts(records, "choice") {
        let Some((value, command)) = value.split_once(' ') else {
            continue;
        };
        let owner = command.split("::").next().unwrap_or_default();
        let Some((_, app)) = APPLICATIONS.iter().find(|(name, _)| *name == owner) else {
            continue;
        };
        read.insert(*app);
        if !excused.contains(command) {
            carried.entry((*app, value)).or_insert(at);
        }
    }
    let applications: BTreeSet<&str> = APPLICATIONS.iter().map(|(_, app)| *app).collect();
    for app in applications.difference(&read) {
        problems.push(format!(
            "no compile gives a value a command of {app} carries, so the gate fails closed"
        ));
    }
    carried
        .into_iter()
        .map(|((app, value), at)| {
            let built = pages.get(value);
            let by = |page: &str| built.is_some_and(|built| built.contains(page));
            let reached = by(app) || by(SHARED);
            Asked {
                name: format!("{app} {value}"),
                at,
                verb: "builds",
                remedy: "Give the user a control that sends it",
                reached,
                engine: by(NO_VIEW),
                elsewhere: built.is_some_and(|built| built.iter().any(|page| *page != NO_VIEW)),
            }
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
            pages.entry(value).or_default().insert(page);
        }
    }
    let mut users = Pages::new();
    for (used, _) in facts(records, "choice-used") {
        if let Some((holder, page)) = used.rsplit_once(' ') {
            users.entry(holder).or_default().insert(page);
        }
    }
    for (held, _) in facts(records, "choice-held") {
        if let Some((value, holder)) = held.split_once(' ') {
            let built = pages.entry(value).or_default();
            built.insert(NO_VIEW);
            built.extend(users.get(holder).into_iter().flatten());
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
                    .is_some_and(|built| built.iter().any(|page| *page != NO_VIEW))
            });
            if *page != NO_VIEW && sent {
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
    let read: BTreeSet<&str> = facts(records, "event-read")
        .filter_map(|(read, _)| read.split_once(' '))
        .filter(|(_, page)| *page != NO_VIEW)
        .map(|(event, _)| event)
        .collect();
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
            name: event.to_owned(),
            at,
            verb: "reads",
            remedy: "Show the user what it says",
            reached: read.contains(event),
            engine: true,
            elsewhere: false,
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
