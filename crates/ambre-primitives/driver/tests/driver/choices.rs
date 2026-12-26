//! The values a command carries, the events, and what builds or reads each
//! (`ARCH-153`).

use crate::harness::{Build, Workspace, of};

/// The facts of `records` named `name`, without their place.
fn facts(records: &[String], name: &str) -> Vec<String> {
    let mut found: Vec<String> = of(records, "fact")
        .into_iter()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            (fields.next() == Some(name)).then(|| fields.next().unwrap_or_default().to_owned())
        })
        .collect();
    found.sort();
    found
}

/// A crate of Toile: its message module, an engine, and `ui` as its view.
fn toile(name: &str, message: &str, logic: &str, ui: &str) -> Vec<String> {
    let ws = Workspace::new(name);
    ws.file(
        "crates/ambre-toile/src/lib.rs",
        "pub mod message;\npub mod logic;\npub mod ui;\n",
    );
    ws.file("crates/ambre-toile/src/message.rs", message);
    ws.file("crates/ambre-toile/src/logic.rs", logic);
    ws.file("crates/ambre-toile/src/ui.rs", ui);
    let test = ws.compile("ambre_toile", "ambre-toile", &[], Build::Test);
    for fact in ["choice", "choice-built", "choice-mapped", "event-read"] {
        assert_eq!(facts(&test, fact), Vec::<String>::new(), "a test build");
    }
    ws.compile("ambre_toile", "ambre-toile", &[], Build::Shipped)
}

const MESSAGE: &str = "\
    #[derive(Clone, Copy, PartialEq)]\n\
    pub enum Shape { Rect, Line, Oval }\n\
    pub enum Ink { Red, Blue }\n\
    pub struct Held<T> { pub inner: Option<Box<T>> }\n\
    pub enum ToileCommand { Undo, Draw { shape: Held<Shape> }, Paint(Vec<Ink>) }\n\
    pub enum ToileEvent { Drawn(Shape), Moved { by: u32 }, Lost, Idle }\n\
    pub trait Flag: Sized { fn from_bool(on: bool) -> Self; }\n\
    impl Flag for Ink { fn from_bool(on: bool) -> Self { if on { Self::Red } else { Self::Blue } } }\n";

// A value is reached through a struct, a box and a list. An event declares its
// variants.
#[test]
fn a_command_carries_each_value_its_fields_reach() {
    let found = toile("choices-carried", MESSAGE, "", "");
    assert_eq!(
        facts(&found, "choice"),
        [
            "Ink::Blue ToileCommand::Paint",
            "Ink::Red ToileCommand::Paint",
            "Shape::Line ToileCommand::Draw",
            "Shape::Oval ToileCommand::Draw",
            "Shape::Rect ToileCommand::Draw",
        ]
    );
    assert_eq!(
        facts(&found, "event"),
        [
            "ToileEvent::Drawn",
            "ToileEvent::Idle",
            "ToileEvent::Lost",
            "ToileEvent::Moved",
        ]
    );
}

// A pattern, a comparison and a derived impl build no value. An arm records
// what it turns into what, and a step inside one type is a control.
#[test]
fn a_value_is_built_where_a_control_gives_it() {
    let found = toile(
        "choices-built",
        MESSAGE,
        "use crate::message::Shape;\npub const ALL: [Shape; 1] = [Shape::Oval];\n",
        "use crate::message::{Flag, Ink, Shape, ToileEvent};\n\
         pub enum Tool { Line, Rect }\n\
         pub fn a() -> Shape { Shape::Rect }\n\
         pub fn b(s: Shape) -> bool { s == Shape::Line || matches!(s, Shape::Oval) }\n\
         pub fn c(t: Tool) -> Option<Shape> {\n\
             match t { Tool::Line => Some(Shape::Line), Tool::Rect => { Some(Shape::Rect) } }\n\
         }\n\
         pub fn d(s: Shape) -> Shape {\n\
             match s { Shape::Rect => Shape::Oval, other => other }\n\
         }\n\
         pub fn e(e: &ToileEvent) -> Shape {\n\
             match e { ToileEvent::Lost | ToileEvent::Idle => Shape::Line, _ => crate::logic::ALL[0] }\n\
         }\n\
         pub fn f(on: bool) -> Ink { Ink::from_bool(on) }\n",
    );
    assert_eq!(
        facts(&found, "choice-built"),
        [
            "Ink::Blue none",
            "Ink::Blue toile",
            "Ink::Red none",
            "Ink::Red toile",
            "Shape::Oval none",
            "Shape::Oval toile",
            "Shape::Rect toile",
        ]
    );
    assert_eq!(
        facts(&found, "choice-mapped"),
        [
            "Shape::Line toile ToileEvent::Idle",
            "Shape::Line toile ToileEvent::Lost",
            "Shape::Line toile Tool::Line",
            "Shape::Rect toile Tool::Rect",
        ]
    );
    assert!(facts(&found, "choice-held").contains(&"Shape::Oval ambre_toile::logic::ALL".into()));
    assert!(facts(&found, "choice-used").contains(&"ambre_toile::logic::ALL toile".into()));
}

// A function that bounds its result by `Default` gives the default of the type.
// A `clone` and a value handed back give none.
#[test]
fn a_default_a_view_asks_for_is_recorded() {
    let message = "\
        #[derive(Clone, Default)]\n\
        pub enum Case { #[default] Any, Exact }\n\
        #[derive(Clone)]\n\
        pub enum Word { Part, Whole }\n\
        impl Default for Word { fn default() -> Self { Self::Part } }\n\
        #[derive(Clone, Default)]\n\
        pub enum Ink { #[default] Red }\n\
        pub fn pick<T: Default>(on: bool, t: T) -> T { if on { t } else { T::default() } }\n\
        pub fn same<T>(t: T) -> T { t }\n";
    let found = toile(
        "choices-default",
        message,
        "",
        "use crate::message::{Case, Ink, Word, pick, same};\n\
         pub fn a(on: bool) -> Case { pick(on, Case::Exact) }\n\
         pub fn b() -> Word { Word::default() }\n\
         pub fn c(i: &Ink) -> Ink { same(i.clone()) }\n",
    );
    assert_eq!(
        facts(&found, "choice-default"),
        ["Case::Any", "Ink::Red", "Word::Part"]
    );
    let mut given = facts(&found, "choice-fallback");
    given.dedup();
    assert_eq!(given, ["Case toile", "Word toile"]);
}

// An arm that does nothing reads no event, and the engine is no page.
#[test]
fn an_event_is_read_where_an_arm_does_something() {
    let found = toile(
        "choices-read",
        MESSAGE,
        "use crate::message::ToileEvent;\n\
         pub fn a(e: &ToileEvent) -> bool { matches!(e, ToileEvent::Lost) }\n",
        "use crate::message::ToileEvent;\n\
         pub fn a(e: ToileEvent, n: &mut u32) {\n\
             match e {\n\
                 ToileEvent::Moved { by } => *n = by,\n\
                 ToileEvent::Drawn(_) | ToileEvent::Idle => {}\n\
                 ToileEvent::Lost => (),\n\
             }\n\
         }\n",
    );
    assert_eq!(
        facts(&found, "event-read"),
        ["ToileEvent::Lost none", "ToileEvent::Moved toile"]
    );
}
