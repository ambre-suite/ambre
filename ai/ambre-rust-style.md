# AMBRE -- RUST CODE RULES

> Applies to every line of Rust an agent writes or modifies.

## Core

Read this section at session start. Each line points to the section below that details it.

* Prefer iterators and combinators to manual loops ([General](#general)).
* Prefer a closed `enum` and a `match` to a trait object ([General](#general)).
* Give every domain value a newtype, inside a function too ([Where a primitive may stay](#where-a-primitive-may-stay)).
* Make a closed set an `enum`, never a `String` ([Where a primitive may stay](#where-a-primitive-may-stay)).
* Keep a bare primitive only in the four places the rule lists ([Where a primitive may stay](#where-a-primitive-may-stay)).
* Add the newtype in the change that adds the concept, never later ([When the type lands](#when-the-type-lands)).
* Keep a `local` primitive only when its four conditions hold; when unsure, type it ([Local values](#local-values)).
* Make a `bool` that a caller writes as a literal an `enum` of two variants ([Booleans](#booleans)).
* Never let a caller unwrap a newtype: validate, bound the arithmetic, derive what holds ([Validation, arithmetic and derives](#validation-arithmetic-and-derives)).
* Wrap a key, a seed, a passphrase or a token in `ambre_core::Secret` ([Secrets](#secrets)).
* Never implement `From` both ways, nor `Deref` to a primitive ([Two bans](#two-bans)).
* Reuse a generic family of `ambre-core` before you write a newtype ([Families](#families)).
* Reuse the type of a concept that exists, and never write a second copy ([Before a line](#before-a-line)).
* Run `just primitives`, and type a site before you add an allowlist line ([The primitive gate](#the-primitive-gate)).
* Never add an allowlist line to make the gate pass ([Before a line](#before-a-line)).
* Give an allowlist line the one category its site takes, and a true note ([Categories](#categories)).
* Run `just map <crate>` before you open code, and `just find <term>` before you grep `specs/` ([Module layout](#module-layout)).
* Lay out modules as an index, `ARCH-135` ([Module layout](#module-layout)):
  * Put only `mod`, `use`, attributes and comments in a `lib.rs` or a `mod.rs` ([Module layout](#module-layout)).
  * Give each `mod` declaration one `///` line ([Module layout](#module-layout)).
  * List the names a `use` there brings in, never a glob ([Module layout](#module-layout)).
  * Keep a production file to 800 lines outside its tests, or state a `layout-exception` ([Module layout](#module-layout)).
  * Write `foo/mod.rs` for a module with children, never `foo.rs` beside `foo/` ([Module layout](#module-layout)).
  * Put tests in a sibling file: `#[cfg(test)] #[path = "x_tests.rs"] mod tests;` ([Module layout](#module-layout)).
  * Make what a sibling file reads `pub(super)`, never `pub(crate)` ([Module layout](#module-layout)).
  * Run `just primitives-rekey` after a move ([Module layout](#module-layout)).
  * Split along responsibilities, never a file per `fn` ([Module layout](#module-layout)).
* Give a screen that decides a `State`, a `Msg` and one `update`, in a file that names no Leptos type ([Forms](#forms)).
* Keep a screen that only shows values and runs commands in plain Leptos ([Forms](#forms)).
* Borrow before you clone, and never allocate on a hot path ([Performance](#performance)).
* Write no `unsafe`, as the Security pillar of the Core of `README.md` states ([Unsafe code and panics](#unsafe-code-and-panics)).
* Never panic outside tests: no `unwrap`, `expect`, `panic!` or out-of-bounds index ([Unsafe code and panics](#unsafe-code-and-panics)).
* Ship code that compiles: every `use`, and no stub ([Complete and commented code](#complete-and-commented-code)).
* Justify a new dependency in the spec that pulls it in ([Dependencies](#dependencies)).
* Comment every non-trivial item, per `ai/ambre-writing-style.md` ([Complete and commented code](#complete-and-commented-code)).

## General

* **Idiomatic.** Prefer iterators and combinators over manual loops.
* **Data-oriented design, no Java-like OOP.** A closed `enum` plus a `match` beats a trait object:
  the compiler proves the dispatch is exhaustive.

## Newtypes

### Where a primitive may stay

* **A newtype for every domain value, inside a function too.** An identifier, a quantity with a
  unit, an index or offset, a secret and a validated value each get their own type. Examples:
  `Id<Message>`, `Instant<Authored>`, `Pos<Row>`, `Emoji(String)`. A closed set of values is
  an `enum`, never a `String`. A `bool` that selects a mode is an `enum` too. A bare `String`,
  `Uuid`, integer, float or `Vec<u8>` is allowed in four places only:
  * free text with no rule;
  * the inside of the newtype that wraps it;
  * the call into a foreign API that takes the primitive;
  * a local value, which stays inside one function or one private struct.

  The type is unwrapped at that call and nowhere else. The compiler then refuses a message id
  passed as a document id, or a row passed as a column (`ambre-spec-testing.md section 2`).

### Values that take a type

These cases take a type, and none of them is `local`, `generic` or `math`:
* A pixel length, a width, a height or a font size that crosses a function boundary is a unit
  quantity.
* A byte count or a byte size is a unit quantity, `Count<Octets>`. Opaque bytes are never
  `math`: a blob is a newtype, or `foreign-api` at the foreign call.
* The length of a constant array stays a `usize`. It becomes a `Count<Octets>` when another crate
  frames bytes with it at run time.
* A value with a parse into a type carries the parsed type, never the text.
* A parse that needs a runtime context still types the parts that parse without it. Only the
  part that needs the context stays text, and the note of its line names that context.
* A total parse whose result type is private to a downstream crate is still a parse. The change
  moves or exposes the type, and never keeps the text.
* Two or more values of one type in a tuple that crosses a function boundary are swap-prone.
  The tuple becomes a struct with a named field for each value.
* A `[T; 2]` array that crosses a function boundary is swap-prone like a tuple. So are two
  parameters of one type with different meanings. Each takes a struct, or a type per meaning.
* An error or a refusal that crosses a function boundary is an `enum`, one variant per kind.
  The code that shows it to a person makes its words. `free-text` covers that display label, and
  never the error that a `Result` or a variant carries.

### Values that keep the primitive

These cases keep the primitive, each under one category:
* A scalar multiplier is `math`, on a public API too: a factor, a ratio or a zoom scale. A
  length, a position, a count, an index or a size is never a multiplier.
* A formula number is `math` inside the formula engine. It is a `Bounded<CellFloat>` once it
  crosses a public struct or the bus.
* A closed set stays an `enum` on every path up to its display label. A site that spells an
  `enum`, or a struct that is no newtype, as a primitive takes the one category its reader
  sets (`ARCH-035`):
  * A reader that decodes or matches the spelling back sets `newtype-inner` for a fieldless
    `enum`, its own representation. That covers the wire, the store, a DOM attribute, a CSS
    word and the name a foreign API knows it by.
  * The same reader sets `generic` for an `enum` that carries data. The site is its codec.
    For the same reader, a struct that is no newtype takes `generic` too. That covers a CSS
    class it derives from its fields, or the CSS variable name of each field.
  * A person sets `free-text`: a display label, or the words a view makes of an error `enum`.
  * A trait method that is a type's own spelling takes the spelling's category, not `trait`:
    the `FromStr` or `TryFrom` of a fieldless `enum` is `newtype-inner`.
* A SQL query, a Lua script and a whole markup document are `free-text`.
* An error that echoes the refused raw value is `generic`, as is a count it gives of that
  value. That holds for the one field of a tuple variant of an error, which the gate would
  pass as `newtype-inner` too. The error itself is an `enum`, as the case above states.
* A vertex layout that the GPU dictates is `foreign-api`. So is a constant that one foreign call
  alone reads.

### When the type lands

A new concept gets its newtype in the change that introduces it, never later. If no type
exists, the change adds one.

### Local values

* **A local value keeps its primitive only when four conditions hold.** The allowlist names it
  `local`, and its note names the reason.
  1. The value crosses no thread, crate, wire, store or public API.
  2. No other value of the same type in its scope means something else.
  3. The value is not a closed set, a validated value, a unit quantity, an id, a key, a secret
     or a version.
  4. Its name, or the single call that reads it, states its meaning.

  When one condition fails, the value takes a type. When you are not sure, give it a type.

  A `local` line names a private site. A site is not private when one of these holds:
  1. its item, field or `fn` is `pub`, `pub(crate)`, `pub(super)` or `pub(in path)`;
  2. it is a field of a type of `ambre-bus`;
  3. it is a field of a type that derives `Serialize`, `Deserialize` or `FromRow`.

  A field of an enum variant is as private as its `enum`. A method of a trait impl is never
  private: the trait reaches it wherever the type goes.

## Booleans

* **A `bool` that a caller writes as a literal is an `enum`.** At `f(true)` the reader sees `true`,
  never what it picks. Such a parameter becomes an `enum` of two variants, each named for what it
  picks. Tests are callers too: a literal in a test makes the parameter an `enum`. This holds
  whatever the category of its line, with one exception. A `trait` line keeps its `bool`, because
  the foreign signature fixes the type.
  * A predicate returns a `bool`: `is_empty()` reads as a question, and its answer stays a `bool`.
  * A `bool` that crosses a thread, crate, wire or store and names a mode or a state is an `enum`
    too. The variant that was `false` comes first, so a postcard frame reads the same.
  * A `bool` field that is not private is an `enum`, unless a foreign schema fixes it. A wrapped
    `bool` counts too: `Option<bool>`, `Cell<bool>`, `RwSignal<bool>`. A `bool` in the signature
    of a closure or a function pointer is no value the field holds: `Box<dyn Fn(bool)>` is a
    callable.
  * The one field of a tuple variant with exactly one field stays a `bool`. The variant names the
    value, as `CellValue::Boolean(bool)` does, so the `bool` selects no mode. A variant with two
    fields, a named field or an `Option<bool>` does not qualify.
  * A store column or a JSON value that records a fact maps to that `enum`. A serde or sqlx
    mapping keeps its stored bytes and its wire bytes. `ambre_core::define_flag!` writes such an
    `enum`: its serde form is a plain `bool`, and its `@sqlx` arm maps it to `BOOLEAN`.
  * A struct that mirrors a schema the workspace does not control keeps its `bool` fields. Its
    lines are `foreign-api`, and the boundary turns each value into the workspace `enum`. OIDC
    claims such as `email_verified` and the response of a third-party API are such schemas.
  * A private `bool` field stays a `bool` under `local` when two conditions hold. Only the impl
    of its own struct writes it, and the four `local` conditions hold.
  * A `bool` parameter or return at a store call or a JSON call may stay a `bool` under
    `generic`. This holds while no caller writes it as a literal. One literal at any caller makes
    it an `enum` (`ARCH-040`).
  * Any other `bool` is a fact that selects no mode. Its allowlist line is `generic`, never
    `math`: a `bool` is not arithmetic.

## Complete newtypes

* **A newtype is complete, so its callers never unwrap it.**

### Validation, arithmetic and derives

* **Validation.** A value with a rule has a fallible constructor, and no other way in.
  Deserialisation goes through that constructor.
* **Arithmetic.** It is limited to the operations the domain allows. A position, a len and a
  difference are three types: `Pos<Row> + Len<Row> -> Pos<Row>` and
  `Pos<Row> - Pos<Row> -> Delta<Row>`, while `Pos<Row> + Pos<Row>` does not compile.
* **Iteration.** `Range<Pos<Row>>` cannot iterate, because `core::iter::Step` is unstable
  (tracking issue rust-lang/rust#73121). So the index family ships `Span<A>`, which implements
  `IntoIterator`. When `Step` reaches stable, implement it for `Pos<A>`. Then replace `Span<A>`
  with `Range` and delete it. The module of the index family carries the same note.
* **Indexing.** A collection indexed by a position is an `IdxVec<A, T>`.
* **Derives.** Each type derives what the code needs: `Ord`, `Hash` and `Default` where they
  hold. A generic type over a marker writes them by hand, as a derive bounds the marker. Its
  serde form is `#[serde(transparent)]` unless the wire says otherwise. A plaintext type
  prints only its length through `Debug`. A secret type prints nothing of its value: it holds
  an `ambre_core::Secret` and derives `Debug`, which prints `Secret([REDACTED])`.

### Secrets

* **Secrets.** A key, a seed, a passphrase or a token is a domain newtype over
  `ambre_core::Secret`, which wipes the value on drop. `Secret` has no `Clone`, no serde, no
  `PartialEq` and no `Display`, so a derive of one on the newtype does not compile. A value two
  owners share is an `Arc<Secret<T>>`, `clone_secret` is the one copy, and equality is
  `ConstantTimeEq`. The value is read through `expose` in four places alone: `ambre-crypto`,
  the Secret module, and the `src/secrets/` of the relay and of the SFU. Other code calls a typed method there, and
  a sink is named in the file of its one foreign call alone (`ambre-spec-zero-knowledge.md
  section 2`, `ARCH-049`).

### Two bans

* **Two bans.** Never implement `From` in both directions, and never implement `Deref` or
  `DerefMut` to a primitive, or to a type that hands one out. Either one turns the newtype back
  into the primitive silently. A slice, an array, a reference, and a `Vec`, `Box`, `Rc`, `Arc`
  or `Cow` hand out their element. A generic `Target = T` counts, bound or not: the gate cannot
  see which instance makes `T` a primitive, so it fails closed. The gate refuses such a `Deref`
  whatever the allowlist says.

### Families

* **Generation.** A family of similar types is one generic type over a marker type. The marker
  carries what differs: an associated type, an associated constant, or a capability trait that
  enables an `impl` block. Hand-written copies drift, and the gate reads no site a macro writes.
  A macro writes a type only where a generic cannot, for example an enum whose variants differ
  per type, as `define_flag!` writes.
* **A newtype over a primitive is an instance of a family.** Over a primitive of the census
  list, it is an instance of a generic of `ambre-core`. A hand-written generic struct outside
  `ambre-core` counts as a newtype. If none fits, a line of
  `specs/1-Foundations/ambre-newtypes.tsv` gives the reason. The families and the marker
  grammar are `specs/1-Foundations/ambre-spec-newtypes.md`, and the gate holds the rule
  (`ARCH-062`).

## The primitive gate

* **The primitive gate holds the rule.** `just primitives` finds every site outside a test whose
  type holds a primitive. Each site is typed, or `specs/1-Foundations/ambre-primitives.tsv` names
  it with a category and a reason (`ambre-spec-testing.md section 2`). A reviewer reads every new
  line of that file by hand (`ARCH-035`).

### Before a line

**A type is the default, and a line is the last resort.** Before a writer adds a line, the writer
answers these questions in this order. The first answer that types the site ends the list, and the
change adds no line.
1. Does a generic family of `ambre-core` fit? `Id`, `Pos`, `Count`, `Seq`, `Bounded`,
   `Validated`, `Px` and `Payload` are some of them. `ambre-spec-newtypes.md section 2` lists
   each one. Reuse the family.
2. Is the value a closed set, a mode, a refusal or an error kind? It is an `enum`.
3. Does the value carry a rule, a bound or a unit? Can a reader confuse it with another value of
   its type? Then it takes a new instance of a family, or a newtype, in this change.
4. Does a type for the same concept exist elsewhere in the workspace? Reuse it, or move it to a
   crate that both users reach. Never write a second copy.
5. Only then does the site take a line. Its note states why each of questions 1 to 4 fails.

A writer who cannot answer a question asks it, in the change or of the user. A writer never adds
a line to make the gate pass. The reviewer refuses a line whose site a family, an `enum` or a new
newtype could type (`ARCH-035`).

### What the gate reads and refuses

The gate reads the code through rustc, with types, once every macro expands (`ambre-spec-testing.md
section 2`). So an alias reads as its target, a foreign one included, and hides no primitive and
no `bool` from a check (`ARCH-044`). A macro of the workspace writes sites as the source does
(`ARCH-043`). A foreign macro writes sites from its own signatures, so a reviewer reads the types
the source hands one (`ARCH-076`).

The gate checks the category word. It also refutes a `newtype-inner` or a `trait` line whose
site lacks the shape stated below (`ARCH-036`). It refutes a `math` line whose name ends on a
unit, such as `delay_ms` (`ARCH-084`). It refuses eight more defects, whatever the line says:
1. a `Deref` or a `DerefMut` to a primitive (`ARCH-037`);
2. a `local` line on a site that is not private (`ARCH-038`);
3. a `bool` field that is not private, unless its line is `foreign-api` (`ARCH-039`);
4. a `bool` parameter that is not private and that a caller writes as a literal, unless its
   line is `trait` (`ARCH-040`);
5. `expose`, `expose_mut` or `clone_secret` named outside `ambre-crypto`, the Secret module and
   the `src/secrets/` of the relay and of the SFU (`ARCH-045`, `ARCH-048`);
6. a name of the `zeroize` crate outside the Secret module (`ARCH-046`);
7. a sink named outside the file of its foreign call (`ARCH-049`);
8. a field of a tuple struct that is not private (`NEWTYPE-001`).

It refuses a `.rs` file no compile of the lint reads, and a unit cargo builds whose record the
driver did not write. A build outside the compiles of the lint is a reviewer's (`ARCH-077`).

The gate catches the accidental misuse of a contributor who writes plain code, and fails
closed on each form it cannot follow. Review holds a deliberate evasion by a committer
(`ARCH-047`).

Test code is what a test build compiles: `cfg(test)`, a test macro, an integration test, a
bench and an example. A module named `*_tests` with no test `cfg`, and code behind a feature such
as `test-helpers`, are read.

### Categories

The categories are a closed set, and no category means "to type later". A value still to type
has no line, so the gate fails until the change types it.
* A `foreign-api` line names the site of the foreign call, never an accessor that wraps it.
* A `newtype-inner` line names the own representation of a type, in the type's own crate. The
  type is one of three:
  * a newtype: a struct with exactly one field, or a type that a workspace `define_*!` macro
    writes. A `PhantomData` marker is not a field in that count;
  * a fieldless `enum`: no variant it builds with holds a field. A variant behind a test
    `cfg` is out of every build, and `V()` or `V {}` holds none;
  * any `enum`, for the one field of a tuple variant with exactly one field.

  The orphan rule may put the impl of a workspace trait for the newtype or the fieldless `enum`
  in the crate of the trait. That impl is the type's own too. The site is one of four:
  1. the field of the newtype;
  2. the one field of a tuple variant, as `FontFamily::Other(String)` holds it;
  3. a parameter of an associated function of a newtype or a fieldless `enum` that returns
     `Self`, `Option<Self>` or `Result<Self, _>`, as `from_byte(u8)`;
  4. the return of a method of a newtype or a fieldless `enum` that takes `self` or `&self`,
     as `byte(self) -> u8`.

  These sites are never `newtype-inner`:
  * a codec of an `enum` that carries data;
  * a field of a variant with two fields, or with a named field;
  * a field of a union, a constant, and a struct of two fields.

  The gate checks the shape, never the meaning. A method can compute a derived value, such as
  a ratio, a size or an index. That value is no representation, so its line takes its own
  true category.
* A `trait` line names a signature that the workspace cannot change. A trait the workspace does
  not own fixes it, or a generic bound the workspace cannot change. A closure or function
  pointer type that a foreign signature requires is `trait` too. A trait the workspace declares
  is ordinary code, and its signatures take types. The workspace chooses a primitive that the
  impl writes as a generic argument of the trait, or as the type it implements for. So
  `impl Add<u32> for Px` and `impl Add<Px> for u32` both take a type at the site.
* The note of a line describes the value truthfully. A reviewer reads the note as code.

### The unwrap report

* **The unwrap report holds the newtype rule inside a body.** The allowlist reads signatures, so a
  body can still unwrap a newtype early. `ARCH-073` states what `ambre-primitives unwrap` refuses,
  and how `specs/1-Foundations/ambre-unwrap.tsv` excuses a key. The driver reads each body with its
  types, so no site is ambiguous. CI runs the report with `--strict`, through `just primitives`.

## Module layout

* **The module layout is an index a reader descends** (`ARCH-135`). A person or a model opens
  `lib.rs`, picks a branch and reads only the file it needs. So:
  * A `lib.rs` or a `mod.rs` holds `mod`, `use`, `extern crate`, attributes and comments. It holds
    no other item: no `struct`, `enum`, `trait`, `impl`, `fn`, `const`, `static`, `type`, macro or
    inline `mod { }`. The owner type of a module moves to a file of its own, such as `state.rs`.
  * Each `mod` it declares carries one `///` line that says what the module is for. The `//!` of
    the module itself carries the detail, and never repeats that line.
  * A `use` there lists the names it brings in, never `pub use child::*`. A reader then finds
    where a name lives from the index alone, without a grep. A private `use super::*`, a glob of a
    `prelude` and a glob under `#[cfg(test)]` stay.
  * A production file holds at most 800 lines outside its test modules. A unit that must be read
    whole states why on a line `// layout-exception: <reason>`.
  * A module with children is `foo/mod.rs` plus its child files, never a `foo.rs` beside a `foo/`
    folder. One shape for every module, and its index sits in its folder.
  * Tests live in a sibling file: `#[cfg(test)] #[path = "x_tests.rs"] mod tests;`. The module path
    stays `x::tests`, so the contract rows that cite a test keep their path.
  * A field or a method a sibling file reads is `pub(super)`, never `pub(crate)`. Below a module of
    the crate root, `pub(super)` reaches one directory. The primitive gate reads it as private, as
    the private item of the old `mod.rs` was (`ARCH-038`).
  * A move changes the keys of the allowlists, never their lines: run `just primitives-rekey`,
    then settle by hand each key it reports as ambiguous.
  * `just map <crate> [path]` prints this index whole: each module, its file and its `///` line.
    Read it before you open a file of the crate.
  * Split along responsibilities, so a usual change touches one or two files. Never a file per
    `fn`, and never a split that makes one algorithm a walk across files.

## Forms

* **A screen that decides is a form.** It holds input the user has not sent yet, and a rule says
  what that input becomes. A filter popover, a sort dialog and a picker with a search are forms. A
  screen that shows values and runs commands is none, and it stays plain Leptos.
* **A form has one state, and a panel has none.** The state belongs to the smallest screen that
  decides. Two forms in one panel are two files.
* **The rules live in `<name>_form_state.rs`** (`CHROME-693`), in a module the host compiles, such as `ui/`.
  The view stays beside the other views. The file declares four items:

  | Item | Holds |
  | :--- | :--- |
  | `struct State` | what the user can change, and what the outside last said |
  | `enum Msg` | what happened: `Typed`, `RuleSaved`, `ApplyPressed`. Never what to do: no `SetText` |
  | `enum Ask` | what the view must do outside: send a command, close |
  | `fn update(&mut self, msg: Msg) -> Vec<Ask>` | every decision, in one `match` over `Msg` |

  A form that never acts outside has no `Ask`, and its `update` returns nothing.
* **`update` sends nothing.** It changes the state and returns the asks. The view runs them.
* **A message names a row by its id, never by its position.** A peer moves a position between the
  press and the update.
* **An event from outside compares before it overwrites.** A field the user may be filling changes
  only when the outside value differs from the last one the state heard.
* **The state keeps the part it compares, never a copy of a shell signal** (`UI-THREAD-059`). A sort
  dialog keeps the offered columns, and its view reads the range from the signal.
* **The view holds the state in one signal**, a plain `RwSignal<State>`. One closure sends a message:
  it calls `update`, then runs each ask.
* **A value that builds a part of the page goes through a memo.** Without it, each message builds
  that part again, and the field in it loses its focus. `ambre_chrome::Show` holds such a memo. A
  text, an attribute or a `prop:` needs none.
* **Focus, scroll and the size of a node stay in a Leptos effect of the view.** They are no
  decisions.
* **A shared control takes a `Signal` and says what was picked** through a `Callback`. It never takes
  an `RwSignal` that it writes: the form is the one writer of its state.
* **Test each rule on the host, then random messages.** A `proptest` run sends any sequence of
  messages and checks what must always hold.

## Performance

* **Minimal allocations.** Borrow before you clone. Never allocate on a hot path.

## Unsafe code and panics

* **No `unsafe` in our code.** A third-party crate with C or C++ bindings is allowed, but native
  Rust is preferred. The workspace lint table forbids `unsafe_code`, and every crate inherits it.
* **No panic.** `unwrap`, `expect`, `panic!`, `unreachable!`, `todo!`, `unimplemented!` and
  out-of-bounds indexing are forbidden outside tests. Return `Result` or `Option` instead. The
  client is WASM: a panic kills the worker, so the user loses the editing session, not one
  operation.

## Dependencies

* **A new dependency needs a written justification**, in the spec that pulls it in. Pure Rust wins
  over a C binding, and the standard library wins over a crate. `just deny` gates licences and
  advisories.

## Complete and commented code

* **Compilation-ready.** Every `use` statement included. No `todo!()`, no stub left behind.
* **Commented.** Every non-trivial item carries one, written per `ai/ambre-writing-style.md`.
