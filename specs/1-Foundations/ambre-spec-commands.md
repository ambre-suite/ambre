# AMBRE -- FEATURE: THE COMMAND MODEL

**Type:** Horizontal (framework)

> Everything the user can ask for has one name. A menu entry, a toolbar button, a keyboard chord
> and a context menu are four ways of asking for the same thing. They agree because they name it
> the same way.

The name is a string, and it lives in a crate that depends on nothing. It is what every view, every
chord table and every mapping to the Logic thread agrees on.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The prefix is `UI-THREAD`, shared with
`ambre-spec-ui.md`, `ambre-spec-clipboard.md` and `ambre-spec-design-tokens.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `UI-THREAD-011` | `INV` | Copy, cut and paste MUST resolve through shared identities, in every application. | this spec section 2 | `ambre_trame::ui::commands::tests::the_clipboard_intents_carry_the_shared_identity`; `ambre_toile::ui::commands::tests::the_clipboard_intents_carry_the_shared_identity` -- each reads the shared identity off its own application's table; `ambre_commands::tests::the_keymap_binds_no_browser_serviced_chord`; `ambre_trame::ui::commands::tests::the_keymap_binds_no_clipboard_chord` -- the other half, that no chord table decodes them a second time | none | verified |
| `UI-THREAD-035` | `INV` | The legacy copy, cut and paste chords MUST name the same identities as the modern ones. | this spec section 2; section 4, row 5 | `ambre_trame::ui::commands::tests::the_clipboard_intents_carry_the_shared_identity`; `ambre_toile::ui::commands::tests::the_clipboard_intents_carry_the_shared_identity` -- each asserts both chord families of the three intents against the one shared identity, so a legacy chord naming a second command fails | none | verified |
| `UI-THREAD-019` | `INV` | A command MUST carry one description of its label, its icon, its chord and its grouping. | this spec section 2 | `ambre_trame::ui::commands::tests::every_command_has_a_label`; `ambre_toile::ui::commands::tests::every_exposed_identity_is_described` -- each walks its application's table and fails on a command whose label is empty; `ambre_trame::ui::commands::tests::every_layout_row_resolves_in_the_registry` -- a laid-out command the table does not describe; `ambre_trame::ui::commands::tests::the_table_has_no_defect`; `ambre_toile::ui::commands::tests::the_table_has_no_defect`; `ambre_prose::ui::commands::tests::the_table_has_no_defect` -- each table through `table_defects`, which `ambre_commands::tests::a_table_names_each_missing_part_of_a_description` shows refusing a duplicate identity, a missing title, a missing group and a blank icon | none | verified |
| `UI-THREAD-036` | `INV` | Every view of a command MUST take what it shows from that description, or from the counted title the application derives beside it, and never declare a label of its own. | this spec section 2 | `ambre_chrome::palette::tests::a_counted_command_answers_under_both_its_names`; `ambre_trame::tests::chrome_ui::the_panel_announces_the_registry_labels` -- the DOM belt queries the rendered `aria-label` of every command of the sheet's context panel against the registry title, so a literal written into it fails; `ambre_toile::tests::chrome_ui::the_button_bars_announce_the_registry_labels` -- the same query over Toile's tool palette and selection toolbar; `ambre_prose::tests::chrome_panel::the_format_bar_announces_the_registry_labels` -- the same query over Prose's format bar; type-level -- a menu row's fields are private and its constructors take the command's description, so no menu or context-menu row can carry a label of its own. The one other, `MenuEntry::suggestion`, takes a word the spell check offers (`PROSE-UI-464`): a word of the document, not a label | none | verified |
| `UI-THREAD-026` | `INV` | A chord MUST resolve to at most one command. | this spec section 2 | type-level -- the chord table is a map keyed by the chord, so a second command bound to a chord replaces the first rather than joining it, and a table holding two commands on one chord does not exist; `ambre_toile::ui::commands::tests::declared_chords_are_distinct`; `ambre_trame::ui::commands::tests::declared_chords_are_distinct` -- no declared default is the one the map would drop | none | verified |
| `UI-THREAD-037` | `INV` | Two commands MUST NOT declare the same default chord. | this spec section 2; derived | `ambre_toile::ui::palette::tests::tool_chords_are_distinct` -- the eight tool chords of one application; `ambre_trame::ui::commands::tests::the_table_has_no_defect`; `ambre_toile::ui::commands::tests::the_table_has_no_defect`; `ambre_prose::ui::commands::tests::the_table_has_no_defect` -- every declared table, where `table_defects` names two entries on one default chord, as `ambre_commands::tests::a_table_names_each_missing_part_of_a_description` drives | none | verified |
| `UI-THREAD-027` | `INV` | The crate that owns command identity MUST depend on no user-interface framework. | this spec section 2 | crate-graph -- its dependency table is empty, so a framework type has no path into it and the crate builds and tests on the host | none | verified |
| `UI-THREAD-028` | `INV` | One chord table MUST serve every platform: the primary accelerator MUST fold the control and the command modifiers. | this spec section 2 | type-level -- a chord's modifier set carries one accelerator bit and no way to name the control and the command keys apart, so no table can declare one platform's chord; `ambre_commands::keybinding::tests::the_control_key_and_the_command_key_fold_into_one_chord` -- the fold itself, which is the one function that still reads the two bits; `ambre_murmure::ui::view::state::tests::the_command_key_holds_the_composer_chords` -- a canvas composer that reads its keys outside the table goes through the same fold | none | verified |
| `UI-THREAD-093` | `INV` | The command key with M MUST make no chord, since the system minimises the window on it. The control key with M MUST stay one. | this spec section 2, ruled by the owner on 2026-12-26 | `ambre_toile::tests::chrome_keys::ctrl_and_m_add_a_slide_and_the_command_key_does_not` -- wasm tier, both key events read by the one function that makes a chord | none | verified |
| `UI-THREAD-076` | `OBS` | A chip MUST write a two-step chord as its two chords apart by a space, as `Ctrl+K K`. | this spec section 2, the two-step chord | `ambre_commands::keybinding::tests::a_two_step_chord_writes_its_steps_apart_by_a_space`; `ambre_commands::tests::the_chip_of_a_command_is_its_chord_its_two_steps_or_its_slash_word` -- the chip of a command is its first chord, else its two-step chord | none | verified |
| `UI-THREAD-078` | `OBS` | A chip MUST write a slash word as a slash, then the label of its item of the slash menu in lowercase, in the interface language. | this spec section 2, the slash word | `ambre_commands::tests::the_chip_of_a_command_is_its_chord_its_two_steps_or_its_slash_word` -- `/table` in English and `/tableau` in French, and no chord for `aria-keyshortcuts` | none | verified |
| `UI-THREAD-096` | `INV` | In a text under edit, the chords that move or erase by word, by line and by text MUST be those of the keyboard of the machine. Off a Mac, `Alt` with Left, Right, Backspace or Delete MUST stay with the browser. | this spec section 2, ruled by the owner on 2026-12-29 | `ambre_commands::text_chord::tests::each_keyboard_has_its_chords_of_a_text`; `::the_boot_sets_the_keyboard_the_chords_read`; `ambre_app::shell::text_chord::a_paragraph_answers_the_chords_of_the_keyboard`; `::a_cell_under_edit_answers_the_chords_of_the_keyboard`; `::the_text_of_a_shape_answers_the_chords_of_the_keyboard` -- wasm tier, from the key pressed to the text held, on the two keyboards; `::alt_with_an_arrow_stays_with_the_browser_outside_a_text` -- a sheet and a board | none | verified |
| `UI-THREAD-097` | `INV` | The boot MUST read the platform once, and only the chords of a text MUST depend on it. | this spec section 2, ruled by the owner on 2026-12-29 | `ambre_belt::opening::tests::the_keyboard_of_a_mac_is_read_at_the_boot` -- browser tier, a page whose browser names a Mac, and one whose browser names Linux; type-level -- the keyboard is a private cell of `text_chord`, which hands out what a chord does in a text and never the keyboard | none | verified |

### 1.2 Resolve a chord

The user presses a chord. The table answers with a command, or with nothing.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `UI-THREAD-038` | `POST` | A chord the table binds MUST resolve to the command it was bound to. | this spec section 2 | `ambre_commands::tests::keymap_resolves_default_bindings` -- it seeds from a command table and asserts the bound chord answers with that command's identity | none | verified |
| `UI-THREAD-039` | `FRAME` | Resolving a chord MUST NOT change the table. | derived | type-level -- the resolve takes the table by shared reference and the map has no interior mutability, so a resolution that binds, rebinds or drops an entry does not compile | none | verified |
| `UI-THREAD-040` | `FAIL` | A chord the table does not bind MUST resolve to no command. | this spec section 3, row 5 | `ambre_commands::tests::keymap_resolves_default_bindings` -- two of its assertions ask for an unbound chord and a bound chord under an extra modifier, and both must answer with nothing | none | verified |

### 1.3 Rebind a chord

The chord table accepts a new binding for a chord that may already carry one.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `UI-THREAD-041` | `POST` | A rebinding MUST report the command it displaced. | this spec section 2 | `ambre_commands::tests::rebinding_reports_the_displaced_command` -- its first assertion reads back the displaced identity, which is what a conflict notice would show | none | verified |
| `UI-THREAD-042` | `FRAME` | A rebinding MUST NOT change the command any other chord resolves to. | derived | `ambre_commands::tests::a_rebinding_leaves_every_other_chord_alone` -- every chord the rebinding did not name resolves to the command it resolved to before | none | verified |

### 1.4 Read a two-step chord

The user presses a chord, then a second chord. The table answers with one command for the pair.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `UI-THREAD-073` | `POST` | A chord that begins a two-step chord MUST run its own command, if it has one, and arm the second step. | this spec section 2, the two-step chord | `ambre_commands::tests::a_two_step_chord_runs_on_its_second_step` -- `Ctrl+K` runs the palette and arms, and pressed again it arms once more | none | verified |
| `UI-THREAD-074` | `POST` | The second step, pressed next, MUST run the command of the two-step chord and disarm the first step. | this spec section 2, the two-step chord | `ambre_commands::tests::a_two_step_chord_runs_on_its_second_step` -- `K` after `Ctrl+K` runs Link and leaves nothing armed, and `K` alone runs nothing | none | verified |
| `UI-THREAD-075` | `FAIL` | Any other chord pressed next, `Escape` included, MUST disarm the first step and resolve as it would alone. | this spec section 2, the two-step chord | `ambre_commands::tests::a_two_step_chord_runs_on_its_second_step` -- `Escape`, `B` and `Ctrl+Shift+K` each resolve as alone, and a `K` after them runs nothing; `ambre_app::platform::browser::tests::a_two_step_chord_runs_on_its_second_key_and_a_pointer_press_disarms_it` -- wasm tier, `Escape` on the document disarms | none | verified |
| `UI-THREAD-077` | `POST` | A pointer press MUST disarm the first step, and no timeout MAY end it. | this spec section 2, the two-step chord | type-level -- the read of a key press takes the armed step and the chord, and no clock; `ambre_app::platform::browser::tests::a_two_step_chord_runs_on_its_second_key_and_a_pointer_press_disarms_it` -- wasm tier, a `pointerdown` between `Ctrl+K` and `K` leaves `K` to the browser | none | verified |
| `UI-THREAD-079` | `FRAME` | Reading a key press MUST NOT change the table: only the armed step moves. | derived | type-level -- the read takes the table by shared reference and returns the step it leaves armed, so a read that binds, rebinds or drops an entry does not compile | none | verified |

* **Budget.** none: resolving a chord is one hash lookup and building a menu walks a table of tens
  of entries, neither of which `ambre-spec-budgets.md` budgets. What a command costs once invoked is
  charged to the operation it produces.
* **Boundary.** none: an identity is a string in memory. It reaches no relay, holds no key and
  opens no socket, and the payload it produces is sealed by the thread that sends it
  (`ambre-spec-zero-knowledge.md`).
* **Verification.** 23 `verified`. The host tier holds every rule that is pure data: resolution,
  refusal, displacement, isolation, the fold and the browser's own chords. It also reads each
  table's whole description, a chord collision included. The browser tier reads the labels the
  button bars announce, and a menu row has no label of its own to show.

---

## 2. MODEL

**CRDT containers.** none. A command is an affordance of the interface. What it produces is a
document operation, and that operation is the only thing the document ever sees.

**The two layers, and why they are two.**

| Layer | Crate | Is |
|---|---|---|
| the identity a view names | `ambre-commands` | a user-interface affordance: a stable namespaced string |
| the payload the Logic thread reads | `ambre-bus` | the inter-thread message an invoked command produces |

Invoking a command **produces** a message; it is not one. Folding the two would put the keyboard
and the document schema in one type.

**The shapes.**

```rust
/// A key a `const` table names, for example "prose.format.bold": its kind
/// is `Commands`, `Icons`, `Categories` or `Canvases`. It lives in
/// `ambre-core`, beside the canvas ids it also names.
pub struct StaticKey<K: KeyKind> { text: &'static str, kind: PhantomData<fn() -> K> }

/// The description every view of a command derives from (`UI-THREAD-019`).
pub struct Command {
    pub id: StaticKey<Commands>,
    /// The words of the label in each interface language (`SETTINGS-044`).
    pub title: TitleWords,
    pub icon: Option<StaticKey<Icons>>,
    /// Every chord it answers, the announced one first (`UI-THREAD-011`).
    pub keybindings: &'static [KeyBinding],
    pub category: StaticKey<Categories>,
    /// The one region the command lives in (`ambre-spec-shell.md`, `CHROME-148`).
    pub home: Home,
    /// One line the tooltip of the icon shows where the name is not enough
    /// (`ambre-spec-shell.md`, `CHROME-185`).
    pub description: Option<fn(&Locale) -> String>,
    /// What else runs it: a two-step chord, or a slash word (`UI-THREAD-073`).
    pub trigger: Trigger,
}

/// What runs a command beside its chords.
pub enum Trigger { Chords, TwoStep(TwoStepChord), Slash(TitleWords) }

/// A chord, then a second chord: Link of Prose answers `Ctrl+K`, then `K`.
pub struct TwoStepChord { pub first: KeyBinding, pub then: KeyBinding }

/// What a surface shows where a chord sits (`UI-THREAD-076`, `UI-THREAD-078`).
pub enum Chip { Chord(KeyBinding), TwoStep(TwoStepChord), Slash(TitleWords) }

/// The six home regions (`ambre-spec-shell.md` section 2). The context bar and the palette
/// reach commands and home none, so neither is a variant.
pub enum Home { StatusBar, ContextPanel, CreationBar, ContextMenu, AmbreMenu, AvatarMenu }

/// The marker of a modifier set, `Flags<ModifierKeys>`: three named members, `PRIMARY`, `ALT`
/// and `SHIFT`. One accelerator member, and no way to name the control and the command keys
/// apart: one table serves every platform (`UI-THREAD-028`).
pub enum ModifierKeys {}

/// Runtime state, derived from the application's state on each query and never stored.
pub struct CommandState { pub enabled: Availability, pub visible: Listing, pub toggled: Toggle }

/// What an application implements so the chrome lists commands without knowing which
/// application it is.
pub trait CommandSource { type Context; }
```

**What is built.** Each application exposes its commands and a function that fills a shared chord
table; the launcher calls both and names no command itself. Two applications declare 68 identities
between them -- 26 and 42.

**Both applications describe their commands, and every view derives.** A table holds a `Command`
per affordance -- label, icon, default chord, category, home region. Trame's context menu, its
context panel and its chord defaults read it. Toile's context menu, tool palette and floating
selection bar read the same table. Nine of Toile's labels had been written twice, once for its
former menu bar and once for the right-click menu. Trame's former toolbar repeated eleven more.

The two menus of the header read each table.

**A control that backs no command keeps its own words**, having no description to read. Underline,
strikethrough, wrap and the decimal steppers emit a `StylePatch` and name no identity.
`CommandSource` is constructed nowhere: the palette is its first reader.

**The chord.** A chord is a modifier set plus a logical key, normalized so a letter is compared in
one case. The table is a map from chord to identity, seeded from the declared defaults and
rebindable. It reports what a rebinding displaced, so a conflict can be shown to the user
(`UI-THREAD-041`). A chord carries at most one command because the table is keyed by it
(`UI-THREAD-026`), and nothing refuses two commands declaring the same default (`UI-THREAD-037`).

**One accelerator, one table.** The modifier set carries `PRIMARY`, and the control key and the
command key both fold into it where a browser event becomes a chord. A table therefore cannot name
one machine's accelerator, and one table serves every platform (`UI-THREAD-028`). A chord is
written "Ctrl+K", which the fold makes true everywhere: a machine whose accelerator is the command
key answers the control key as well. One chord stays apart: the command key and M are the system's
(`UI-THREAD-093`).

**The chords of a text.** The table above never asks which machine it runs on. A text under edit
does, since a Mac moves by word with Option and any other keyboard with `Ctrl`. The boot reads the
platform once (`UI-THREAD-097`), and one function says what a chord does in a text
(`UI-THREAD-096`):

| Chord, `Shift` extending a move | Off a Mac | On a Mac |
| :--- | :--- | :--- |
| `Ctrl` or Command, with Left or Right | by word | to the ends of the line drawn |
| `Ctrl` or Command, with Up or Down | what the application does with it | to the ends of the text |
| `Ctrl` or Command, with Backspace | erases the word before | erases up to the start of the line drawn |
| `Ctrl` or Command, with Delete | erases the word after | what Delete does alone |
| `Alt` or Option, with Left or Right | the browser's | by word |
| `Alt` or Option, with Backspace or Delete | the browser's | erases a word |

On a Mac the control key still folds into the accelerator, so `Ctrl` answers there as Command does.
A field of the browser, in a dialog or in the formula bar, takes these chords from the system.

**Known limit.** The composer of Murmure does not read this function yet. There `Alt` and `Ctrl`
both move by word on every keyboard.

**The two-step chord.** A command may answer a chord, then a second chord. The table keeps each
pair beside the chords, and reads each key press with the first step the press before it armed:

| Key press | With no step armed | With the first step armed |
| :--- | :--- | :--- |
| the first step | runs its own command, if any, and arms (`UI-THREAD-073`) | the same |
| the second step | resolves alone | runs the two-step chord, and disarms (`UI-THREAD-074`) |
| any other chord, `Escape` included | resolves alone | resolves alone, and disarms (`UI-THREAD-075`) |
| a modifier alone | nothing | nothing, and the step stays armed |

A pointer press disarms the step, so a key typed after a click is never a second step. No timeout
ends it (`UI-THREAD-077`).

The first step shows what its own command shows. In Prose, `Ctrl+K` opens
the palette, and `K` next closes it and runs Link (`ambre-spec-shell.md`, `CHROME-575`).

**The chip.** A surface shows the chip of a command where a chord sits: the palette, a tooltip, a
row of a menu. The chip is the first chord, else the two-step chord, else the slash word.

A two-step chord reads `Ctrl+K K`, as `research/mockups/shared-chrome.html` writes it
(`UI-THREAD-076`). A slash word reads a slash, then the label of
the item of the Prose slash menu, lowercased: `/table` (`UI-THREAD-078`). The item and the command
read one constant, so the word shown is the word that picks the item. Only a chord has a form in
`aria-keyshortcuts`, as the mockup writes it.

**A command may answer several chords.** A description carries a list, the announced chord first.
Redo answers `Ctrl+Shift+Z` and `Ctrl+Y`; each clipboard intent answers a modern chord and a legacy
one. The lists the applications share -- undo, redo, cut, copy, paste -- are declared in the
identity crate. The pair is decided once, and no application binds an alias beside its table.

**The clipboard is described here and decoded by the browser.** Cut, copy and paste carry one
identity each, shared by every application and prefixed by none, because the intent belongs to no
application. Their chords are declared so a surface announces them, and the seeding leaves them out
of the table (`UI-THREAD-011`). The browser raises the three events itself, on the modern and the
legacy chords alike (`ambre-spec-text-input.md`, `CHROME-021`).

**One direction only.** A trigger names an identity, the identity produces a message, and the
message mutates the document. The event comes back, and the chrome reads the state the Logic thread
reported. No view sets its own toggle from the click that raised it (`ambre-spec-chrome.md`,
`CHROME-010`).

```mermaid
flowchart TD
    A[menu, toolbar, chord or context menu] --> B[command identity]
    B --> C[message to the Logic thread]
    C --> D[document mutation]
    D --> E[event in return]
    E --> F[UI thread dispatcher]
    F --> G[chrome signals: a control shows its new state]
    F --> H[content repaint]
```

**Code.**

* `crates/ambre-commands/src/command.rs` -- the identity, the description and the state;
* `crates/ambre-commands/src/keymap.rs` -- the chord table;
* `crates/ambre-commands/src/shared.rs` -- the clipboard identities and the chord lists every
  application takes;
* `crates/ambre-commands/src/keybinding.rs` -- the chord, the logical key and the fold;
* `crates/ambre-chrome/src/command.rs` -- the reactive state store and the browser translation;
* `crates/ambre-trame/src/ui/commands.rs` -- Trame's descriptions and its context-menu layouts,
  host-compiled so a test reaches a label without a browser;
* `crates/ambre-trame/src/chrome/commands.rs` -- the menu rows built from them, the chord bindings
  and the inbound event mirrors. `crates/ambre-trame/src/chrome/icons.rs` -- `StaticKey<Icons>` to the icon
  asset, which keeps one application's icon set out of the shared crate;
* `crates/ambre-toile/src/ui/commands.rs` -- Toile's descriptions, over the identities that stay
  beside the resolver of each surface (`ui::menu`, `ui::menu_bar`, `ui::palette`, `ui::find`).
  `crates/ambre-toile/src/chrome/icons.rs` -- the same handle-to-asset map as Trame's.

---

## 3. SURFACE

| Trigger | Behaviour |
|---|---|
| a menu entry or a toolbar button | names an identity; the launcher maps it to a message |
| a keyboard chord | translated to a chord, resolved in the table, then the same path |
| a context menu entry | the same path, on the selection under the pointer |
| the command palette | searches every identity the active application declares (`ambre-spec-chrome.md`, `CHROME-008`) |
| a chord that no table binds | nothing happens, and no message is sent |
| a key the model does not name | rejected before it reaches a command (`ambre-spec-chrome.md`, `CHROME-005`) |

A control shows enabled, visible and toggled as the Logic thread reported them. A command that
changes nothing does not refresh them.

---

## 4. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The identity is a namespaced string, not an enumeration | one enumeration of every command in the shared crate | it would name every command of every application in a crate that must stay a leaf, and an application could not add a command without touching it. The launcher has to resolve a command without knowing which application declared it |
| The identity crate depends on nothing | putting the identity beside the chrome components that consume it | the crate is depended on by every application and by the chrome toolkit at once, so any dependency it takes is taken by both sides of the interface. An empty dependency table also makes it testable on the host, which is where its tests run today |
| The registry is filled before the next surface is written | filling it after those surfaces, once 68 commands have become several hundred | a label at the view is copied once per view, so every surface still unwritten pays the duplication again: the palette, which can borrow no label from any menu, and the whole Prose toolbar |
| Runtime state is derived on each query, never stored on the description | caching enabled and toggled on the command | a stored state is a second copy of what the document already knows, and the two agree until one path forgets to refresh. Deriving is the same rule `UI-THREAD-003` states for every piece of interface state |
| Copy, cut and paste ride the browser's events | decoding the three chords in the keyboard path beside every other command | the browser raises them with the clipboard attached, and decoding the chords again means guessing when the browser will also act. What the chords must agree on is the identity they name, so the table describes the three intents and the seeding refuses to bind their chords |
| The two accelerator keys fold, they are not mapped per platform | reading the platform at boot and translating each table entry into the local accelerator | a table that names one platform's accelerator is a table per platform, and the second one is written by whoever notices the first is wrong. The price is that a Mac's own control chords reach the same command as its command chords. The owner allowed one use of the platform on 2026-12-29, and no other: the chords that move and erase in a text (`UI-THREAD-096`), which no table declares |
| The shared chords live in the identity crate, not in an application | each application declaring the alias beside its own table, which is where the Ctrl+Y alias sat | the pair `Ctrl+Shift+Z` and `Ctrl+Y` is one decision, and an application that declares it a second time is where the two drift apart. The crate that owns what a chord is owns which chords the universal operations answer |
| The title is its words in each language, on the description | a static label on the description | it makes a command untranslatable, and a title is read by every view |
| The title is its words in each language, on the description | a translation table in the shared crate | it makes the leaf own the words of every application. The words stay on the description each view derives from |
| The first step of a two-step chord runs its own command at once | holding the first step back until the next key, as an editor with chords and no command on the first step does | `Ctrl+K` opens the palette in every application. A palette that opens only on the next key, or after a timeout, opens late on every use, to serve the one command of Prose that takes a second step |
| No timeout ends the first step | a timeout of about a second, after which `K` types into the palette | the same key would run Link or search the palette by the speed of the hand, which no person predicts. The cost is a query that starts with `K` right after `Ctrl+K`. The search field of the header opens the palette with no step armed |
| The title is its words in each language, on the description | a function of the locale per title | each function cost Main about 47 bytes beyond its words. On 2026-11-25, `just size` read 11 875 bytes of growth for 185 titles as functions, and 7 516 as data |

---

## 5. NOT BUILT, AND NOT YET RULED

* **A chord is written with the control key, on every platform.** The fold makes the rendering
  true rather than idiomatic: a Mac shows "Ctrl+K" for a chord the command key also answers.
  Writing the platform glyph is a chrome concern, and no surface asks for it.
* **The two declared tables have no common namespace rule.** The identities read
  `trame.<area>.<verb>` and `toile.<area>.<verb>` by habit, the three shared clipboard identities
  read `clipboard.<verb>`, and nothing refuses a fourth shape.
* **Nothing rules on which operations are shared beyond the clipboard.** Undo and redo share their
  chords and keep an identity per application, which is the state the two surfaces need today. No
  document says where that line is.
* **Nothing rules on a user rebinding.** The table accepts one and reports the displacement. No
  document says where a rebinding is stored, whether it survives a reload, or how a conflict is
  shown.
* **A command declared by no menu is unreachable.** The palette lists what the application
  declares, so an identity in the list with no entry anywhere is reachable. An identity that is in
  neither is invisible, and nothing detects it.
* **Nothing rules on a chord while an edit session is open.** The inline editor consumes keys and
  the chord path also sees them, and which one wins is decided per application.

---

## 6. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| The components a command is shown in: the menu, the toolbar, the palette, the context menu | `ambre-spec-chrome.md` |
| How a browser key event becomes a modelled key at all | `ambre-spec-chrome.md`, `CHROME-005` |
| Why a control never sets its own toggle | `ambre-spec-chrome.md`, `CHROME-010` |
| The keyboard path a text editor consumes before any chord | `ambre-spec-text-input.md` |
| The message an invoked command produces, and its transport | `ambre-spec-architecture.md section 2` |
| What copy, cut and paste actually carry | `ambre-spec-clipboard.md` |
| Which language a document's content is formatted in | `ambre-spec-locale.md` |
| The commands each application declares | each application's feature documents |
