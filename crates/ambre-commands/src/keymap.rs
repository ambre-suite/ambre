//! The chords of a registry, one binding per chord.

use super::*;
use ambre_core::{Commands, Count, NarrowCount, StaticKey};
use std::collections::HashMap;

/// The chords a [`Keymap`] binds, one per binding.
pub enum Bindings {}

impl NarrowCount for Bindings {
    const NAME: StaticKey<ambre_core::DebugNames> = StaticKey::new("Bindings");
}

/// Resolves keyboard chords to commands: a `HashMap<KeyBinding, StaticKey<Commands>>`.
///
/// Seeded from each command's declared chords; the chrome may later rebind
/// entries from user preferences via [`Keymap::bind`].
#[derive(Default)]
pub struct Keymap {
    map: HashMap<KeyBinding, StaticKey<Commands>>,
    /// The two-step chords, by their two steps (`UI-THREAD-073`).
    two_steps: HashMap<TwoStepChord, StaticKey<Commands>>,
}

/// The first step of a two-step chord the keymap holds between two key
/// presses (`UI-THREAD-073`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Armed {
    /// No first step waits.
    #[default]
    Idle,
    /// This chord began a two-step chord, and the next chord ends it.
    After(KeyBinding),
}

/// What one key press runs, as [`Keymap::read`] reads it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Runs {
    /// The key runs no command: it does what it does alone.
    Nothing,
    /// The chord alone runs this command.
    Chord(StaticKey<Commands>),
    /// The chord ends a two-step chord, which runs this command.
    SecondStep(StaticKey<Commands>),
}

/// One key press as the keymap reads it: what it runs, and the step it leaves
/// armed for the next press.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KeyPress {
    pub runs: Runs,
    pub armed: Armed,
}

impl Keymap {
    pub fn new() -> Self {
        Self::default()
    }

    /// Build from one or more command tables. Later tables override earlier
    /// ones on a chord collision; same-table collisions keep the last seen.
    pub fn from_commands<'a>(tables: impl IntoIterator<Item = &'a [Command]>) -> Self {
        let mut km = Self::new();
        for table in tables {
            km.bind_table(table);
        }
        km
    }

    /// Register every chord a table declares, except the chords of the
    /// identities the browser services itself. The table announces those and
    /// the keymap never resolves them. No path decodes a copy twice
    /// (`ambre-spec-commands.md`, `UI-THREAD-011`).
    ///
    /// The one seeding path an application calls, so the exception holds
    /// wherever a table is loaded.
    pub fn bind_table(&mut self, commands: &[Command]) {
        for cmd in commands
            .iter()
            .filter(|c| !shared::BROWSER_SERVICED.contains(&c.id))
        {
            for &kb in cmd.keybindings {
                self.map.insert(kb, cmd.id);
            }
            if let Trigger::TwoStep(chord) = cmd.trigger {
                self.two_steps.insert(chord, cmd.id);
            }
        }
    }

    /// Bind (or rebind) a two-step chord to a command. Returns the command
    /// it displaced, if any.
    pub fn bind_two_step(
        &mut self,
        chord: TwoStepChord,
        id: StaticKey<Commands>,
    ) -> Option<StaticKey<Commands>> {
        self.two_steps.insert(chord, id)
    }

    /// Read one key press, `armed` being the step the press before it left.
    ///
    /// * The second step of the armed two-step chord runs its command, and
    ///   disarms (`UI-THREAD-074`).
    /// * Any other chord resolves as it would alone, and disarms. Escape is
    ///   such a chord (`UI-THREAD-075`).
    /// * A chord that begins a two-step chord runs its own command, if it has
    ///   one, and arms the second step (`UI-THREAD-073`).
    ///
    /// No clock reads here: only the next chord, or a pointer press the
    /// caller reads, ends the step (`UI-THREAD-077`).
    pub fn read(&self, armed: Armed, chord: KeyBinding) -> KeyPress {
        if let Armed::After(first) = armed
            && let Some(id) = self.two_steps.get(&TwoStepChord { first, then: chord })
        {
            return KeyPress {
                runs: Runs::SecondStep(*id),
                armed: Armed::Idle,
            };
        }
        let runs = self.resolve(chord).map_or(Runs::Nothing, Runs::Chord);
        let begins = self.two_steps.keys().any(|steps| steps.first == chord);
        KeyPress {
            runs,
            armed: if begins {
                Armed::After(chord)
            } else {
                Armed::Idle
            },
        }
    }

    /// Bind (or rebind) a chord to a command. Returns the command it displaced,
    /// if any -- useful to surface shortcut conflicts to the user.
    pub fn bind(&mut self, kb: KeyBinding, id: StaticKey<Commands>) -> Option<StaticKey<Commands>> {
        self.map.insert(kb, id)
    }

    /// Remove a binding, returning the command it pointed at.
    pub fn unbind(&mut self, kb: KeyBinding) -> Option<StaticKey<Commands>> {
        self.map.remove(&kb)
    }

    /// Resolve a chord to the command it triggers, if any.
    pub fn resolve(&self, kb: KeyBinding) -> Option<StaticKey<Commands>> {
        self.map.get(&kb).copied()
    }

    /// The chords the keymap binds.
    pub fn len(&self) -> Count<Bindings> {
        Count::of(self.map.len())
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty() && self.two_steps.is_empty()
    }
}
