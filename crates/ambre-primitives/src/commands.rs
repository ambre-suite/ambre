//! The command gate (`ARCH-148`): a variant of an application command that no
//! view, no chrome and no launcher code builds is refused.
//!
//! The engine of a command and its tests may exist while no control sends it.
//! The user then has a feature they cannot reach, and every test is green. The
//! driver records each variant the command types declare and each expression
//! that builds one (`driver/src/commands.rs`). This module joins the two.
//!
//! A line of the exceptions file excuses a variant, for one of two causes:
//!
//!   * `engine`: the Logic side alone sends it. The driver must have read an
//!     expression of that side that builds it;
//!   * `story`: the control is still to build. The line names an open story of
//!     the roadmap, so the exception ends when the story ships.
//!
//! A fourth field names the sibling that serves the page in place of the
//! variant, when one does. A view must build that sibling, so the line shows
//! a dead command and not a feature the user lacks.
//!
//! The file excuses the values and the events of `choices.rs` too, which this
//! judge hands over.
//!
//! A line whose variant a view builds is stale, and so is a line that names no
//! variant. The file only shrinks on its own.
//!
//! The gate reads the shipped Wasm build of seven crates and no test target. It
//! is a run of its own. The run on a change reads the changed crates alone,
//! and a sender may live in another one (`ARCH-142`).

use std::collections::{BTreeMap, BTreeSet};

use crate::allowlist::LineNo;
use crate::choices;
use crate::records::Records;
use crate::run::Compile;

/// The exceptions file, relative to the workspace root.
pub const COMMANDS: &str = "specs/1-Foundations/ambre-commands.tsv";

/// The roadmap, the one schedule of the stories.
pub const ROADMAP: &str = "specs/ambre-roadmap.md";

/// The header line, the first line of the file that is not a comment.
const HEADER: &str = "command\tcause\treason\tsibling";

/// The command types the driver reads. A type no unit declares fails closed:
/// a rename would otherwise empty the gate.
const TYPES: &[&str] = &[
    "ProseCommand",
    "FindCommand",
    "SpellingCommand",
    "StyleCommand",
    "TrameCommand",
    "ToileCommand",
    "MurmureCommand",
    "SpaceCommand",
];

/// The crates that declare a command or build one.
pub const CRATES: &[&str] = &[
    "ambre-app",
    "ambre-chart-panel",
    "ambre-logic",
    "ambre-murmure",
    "ambre-prose",
    "ambre-toile",
    "ambre-trame",
];

/// Whether the gate runs a lint line: the shipped Wasm build of every member.
pub fn shipped(line: &Compile) -> bool {
    let has = |word: &str| line.args.iter().any(|arg| arg == word);
    has("--workspace") && has("--lib") && has("wasm32-unknown-unknown")
}

/// Why a variant that no view builds stays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cause {
    /// The Logic side alone sends it, for the reason the line gives.
    Engine,
    /// The open story that builds its control.
    Story(String),
    /// The value serves another application, for the reason the line gives.
    Apart,
}

/// What one line of the file says of its variant.
#[derive(Debug)]
pub struct Excuse {
    pub line: LineNo,
    pub cause: Cause,
    /// The variant a view sends in place of this one.
    pub sibling: Option<String>,
}

/// Which side of the code builds a variant. A view counts over the engine,
/// since the user reaches the command through it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Side {
    Engine,
    View,
}

/// The defects of the commands against the exceptions file and the roadmap.
/// A text is `None` when its file cannot be read.
pub fn judge(records: &Records, text: Option<&str>, roadmap: Option<&str>) -> Vec<String> {
    let Some(text) = text else {
        return vec![format!("cannot read {COMMANDS}")];
    };
    let Some(roadmap) = roadmap else {
        return vec![format!("cannot read {ROADMAP}")];
    };
    let open = open_stories(roadmap);
    let (lines, mut problems) = parse(text);
    let (listed, others): (BTreeMap<_, _>, BTreeMap<_, _>) =
        lines.into_iter().partition(|(name, _)| of_command(name));
    let declared: BTreeMap<&str, &str> = records
        .facts
        .iter()
        .filter(|(name, _, _)| name == "command")
        .map(|(_, command, at)| (command.as_str(), at.as_str()))
        .collect();
    for name in TYPES {
        if !declared
            .keys()
            .any(|command| command.split("::").next() == Some(*name))
        {
            problems.push(format!(
                "no compile declares {name}, so the gate reads none of its variants, and fails \
                 closed. Name the type in the driver and here"
            ));
        }
    }
    let built = senders(records);
    for (command, at) in &declared {
        let side = built.get(command).copied();
        match (listed.get(*command), side) {
            (None, Some(Side::View)) => {}
            (Some(Excuse { line, .. }), Some(Side::View)) => problems.push(format!(
                "{COMMANDS}:{line}: a view builds {command}, so the line is stale. Remove it"
            )),
            (None, Some(Side::Engine) | None) => problems.push(format!(
                "{at}: no view, no chrome and no launcher code builds {command}{}. Give the user \
                 a control that sends it, remove it, or add a line to {COMMANDS}",
                match side {
                    Some(_) => ", and the Logic side does",
                    None => "",
                }
            )),
            (
                Some(Excuse {
                    line,
                    cause: Cause::Engine,
                    ..
                }),
                None,
            ) => problems.push(format!(
                "{COMMANDS}:{line}: no code of the Logic side builds {command}, so its cause is \
                 not `engine`"
            )),
            (
                Some(Excuse {
                    line,
                    cause: Cause::Story(story),
                    ..
                }),
                _,
            ) if !open.contains(story.as_str()) => {
                problems.push(format!(
                    "{COMMANDS}:{line}: {command} waits for {story:?}, and no open row of \
                     {ROADMAP} carries that name"
                ));
            }
            (
                Some(Excuse {
                    line,
                    cause: Cause::Apart,
                    ..
                }),
                _,
            ) => problems.push(format!(
                "{COMMANDS}:{line}: {command} is a command of one application, so its cause is \
                 not `apart`"
            )),
            (Some(_), _) => {}
        }
    }
    let excused = listed.keys().map(String::as_str).collect();
    problems.extend(choices::judge(records, &others, &excused, &open));
    for (name, Excuse { line, sibling, .. }) in listed.iter().chain(&others) {
        if let Some(sibling) = sibling
            && built.get(sibling.as_str()) != Some(&Side::View)
        {
            problems.push(format!(
                "{COMMANDS}:{line}: no view builds {sibling}, so nothing serves the page in \
                 place of {name}"
            ));
        }
    }
    for (command, Excuse { line, .. }) in &listed {
        if !declared.contains_key(command.as_str()) {
            problems.push(format!(
                "{COMMANDS}:{line} names no variant: {command}. Remove it"
            ));
        }
    }
    problems
}

/// Whether a line names a variant of a command type.
fn of_command(name: &str) -> bool {
    name.split_once("::")
        .is_some_and(|(owner, _)| TYPES.contains(&owner))
}

/// The side that builds each command: by an expression, or by the call of a
/// function of the message module that builds it.
fn senders(records: &Records) -> BTreeMap<&str, Side> {
    let pairs = |fact: &'static str| {
        records
            .facts
            .iter()
            .filter(move |(name, _, _)| name == fact)
            .filter_map(|(_, value, _)| value.split_once(' '))
    };
    let called = pairs("command-helper").flat_map(|(command, helper)| {
        pairs("command-called")
            .filter(move |(path, _)| *path == helper)
            .map(move |(_, side)| (command, side))
    });
    let mut built = BTreeMap::new();
    for (command, side) in pairs("command-built").chain(called) {
        let side = match side {
            "view" => Side::View,
            _ => Side::Engine,
        };
        let known = built.entry(command).or_insert(side);
        *known = side.max(*known);
    }
    built
}

/// The name of each story whose box is empty.
fn open_stories(roadmap: &str) -> BTreeSet<&str> {
    roadmap
        .lines()
        .filter_map(|line| line.strip_prefix("| `[ ]` "))
        .filter_map(|rest| rest.split_once(" | "))
        .map(|(name, _)| name.trim())
        .collect()
}

/// The lines of the file by command, and the defects of its format. The
/// format breaks on five defects:
///
/// * a header that differs;
/// * a line of other than three fields and one more for a sibling;
/// * a cause outside the closed set;
/// * an empty reason;
/// * a command that two lines carry.
fn parse(text: &str) -> (BTreeMap<String, Excuse>, Vec<String>) {
    let mut listed = BTreeMap::new();
    let mut problems = Vec::new();
    let mut lines = text
        .lines()
        .enumerate()
        .map(|(i, line)| (LineNo::new(i + 1), line))
        .filter(|(_, line)| !line.starts_with('#') && !line.trim().is_empty());
    if lines.next().map(|(_, line)| line) != Some(HEADER) {
        problems.push(format!("{COMMANDS}: the header must read {HEADER:?}"));
    }
    for (number, line) in lines {
        let fields: Vec<&str> = line.split('\t').map(str::trim).collect();
        let [command, cause, reason, rest @ ..] = fields.as_slice() else {
            problems.push(format!(
                "{COMMANDS}:{number}: {} fields, want {HEADER:?}",
                fields.len()
            ));
            continue;
        };
        let sibling = match rest {
            [] => None,
            [sibling] if !sibling.is_empty() => Some((*sibling).to_owned()),
            _ => {
                problems.push(format!(
                    "{COMMANDS}:{number}: the fourth field is the last, and names a sibling"
                ));
                continue;
            }
        };
        if reason.is_empty() {
            problems.push(format!("{COMMANDS}:{number}: the reason is empty"));
            continue;
        }
        let cause = match *cause {
            "engine" => Cause::Engine,
            "story" => Cause::Story((*reason).to_owned()),
            "apart" => Cause::Apart,
            other => {
                problems.push(format!(
                    "{COMMANDS}:{number}: the cause {other:?} is none of `engine`, `story` and \
                     `apart`"
                ));
                continue;
            }
        };
        if listed
            .insert(
                (*command).to_owned(),
                Excuse {
                    line: number,
                    cause,
                    sibling,
                },
            )
            .is_some()
        {
            problems.push(format!("{COMMANDS}:{number}: a second line for {command}"));
        }
    }
    (listed, problems)
}

#[cfg(test)]
#[path = "commands_tests.rs"]
pub mod tests;
