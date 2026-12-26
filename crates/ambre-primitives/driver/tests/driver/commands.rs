//! The senders of each application command, read with types (`ARCH-148`).

use crate::harness::{Build, Workspace, of};

/// The command facts of `records`, without their place.
fn facts(records: &[String]) -> Vec<String> {
    of(records, "fact")
        .into_iter()
        .filter(|l| l.starts_with("command"))
        .filter_map(|l| l.rsplit_once('\t').map(|(head, _)| head.replace('\t', " ")))
        .collect()
}

// A view builds a command under an alias, through a renamed `use`, through a
// macro and as a function. It also calls a function of the message module that
// builds one. A pattern and a test build nothing the gate counts.
#[test]
fn a_command_is_sent_where_an_expression_builds_it() {
    let ws = Workspace::new("commands");
    ws.file(
        "crates/ambre-toile/src/lib.rs",
        "pub mod message;\npub mod logic;\npub mod ui;\n",
    );
    ws.file(
        "crates/ambre-toile/src/message.rs",
        "#[derive(Clone)]\n\
         pub enum ToileCommand { Undo, Lock { on: bool }, Move(u32), Replay, Never, Export(u8) }\n\
         pub enum Other { Undo }\n\
         impl ToileCommand { pub fn export(f: u8) -> Self { Self::Export(f) } }\n",
    );
    ws.file(
        "crates/ambre-toile/src/logic.rs",
        "use crate::message::ToileCommand;\n\
         pub fn replay() -> ToileCommand { ToileCommand::Replay }\n\
         pub fn run(c: &ToileCommand) -> bool { matches!(c, ToileCommand::Never) }\n",
    );
    ws.file(
        "crates/ambre-toile/src/ui.rs",
        "use crate::message::{Other, ToileCommand as Sent};\n\
         type Alias = Sent;\n\
         macro_rules! lock { () => { Alias::Lock { on: true } } }\n\
         pub fn a() -> Sent { Sent::Undo }\n\
         pub fn b() -> Sent { lock!() }\n\
         pub fn c() -> Option<Sent> { Some(1).map(Sent::Move) }\n\
         pub fn d() -> Other { Other::Undo }\n\
         pub fn e(c: &Sent) -> bool { if let Sent::Never = c { true } else { false } }\n\
         pub fn g() -> Option<Sent> { Some(Sent::export(1)) }\n\
         #[cfg(test)]\n\
         pub fn f() -> Sent { Sent::Never }\n",
    );
    let mut found = facts(&ws.compile("ambre_toile", "ambre-toile", &[], Build::Shipped));
    found.sort();
    assert_eq!(
        found,
        [
            "command ToileCommand::Export",
            "command ToileCommand::Lock",
            "command ToileCommand::Move",
            "command ToileCommand::Never",
            "command ToileCommand::Replay",
            "command ToileCommand::Undo",
            "command-built ToileCommand::Lock view",
            "command-built ToileCommand::Move view",
            "command-built ToileCommand::Replay engine",
            "command-built ToileCommand::Undo view",
            "command-called ambre_toile::message::{impl#0}::export view",
            "command-helper ToileCommand::Export ambre_toile::message::{impl#0}::export",
        ]
    );
    let test = facts(&ws.compile("ambre_toile", "ambre-toile", &[], Build::Test));
    assert_eq!(test, Vec::<String>::new());
}
