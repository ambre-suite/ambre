//! The variants of each application command, and where the code builds them
//! (`ARCH-148`).
//!
//! An engine may hold a command and its tests while no control sends it. The
//! driver records each variant of the types [`COMMANDS`] names. It records
//! each expression that builds one too, with the side of its file: the view
//! or the engine. The judge joins the two over every unit.
//!
//! The message module may build a command in a function a view calls, as
//! `ToileCommand::export` does. The driver records the function and each call
//! of it, and the judge takes the caller as the sender.
//!
//! A pattern builds nothing, so a match that names every variant proves no
//! sender. An alias, a `use` that renames the type and a macro all resolve to
//! the variant they build.

use rustc_hir as hir;
use rustc_hir::def::{CtorOf, DefKind, Res};
use rustc_hir::def_id::{DefId, LocalDefId};
use rustc_lint::LateContext;
use rustc_middle::ty::{self, TyCtxt};

use crate::Gate;
use crate::bounds::{application_source, view_module};
use crate::checks::shown_paths;
use crate::place;

/// The command types, each with the crate that declares it.
const COMMANDS: &[(&str, &str)] = &[
    ("ambre_prose", "ProseCommand"),
    ("ambre_prose", "FindCommand"),
    ("ambre_prose", "SpellingCommand"),
    ("ambre_prose", "StyleCommand"),
    ("ambre_trame", "TrameCommand"),
    ("ambre_toile", "ToileCommand"),
    ("ambre_murmure", "MurmureCommand"),
    ("ambre_murmure", "SpaceCommand"),
];

/// The launcher, which holds the hosts of the views and the shell.
const LAUNCHER: &str = "crates/ambre-app/src/";

/// The module that declares the commands. What it builds is no evidence of a
/// sender, but the call of a function that builds it is.
const MESSAGE: &str = "message";

/// The side of the code a file belongs to, as the fact names it. `None` for
/// a file of no application.
fn side(f: &str) -> Option<&'static str> {
    if f.starts_with(LAUNCHER) || view_module(f) {
        return Some("view");
    }
    let rest = match application_source(f) {
        Some(rest) => rest,
        None => f.strip_prefix("crates/ambre-logic/src/")?,
    };
    let message = rest
        .strip_prefix(MESSAGE)
        .is_some_and(|tail| tail == ".rs" || tail.starts_with('/'));
    Some(if message { MESSAGE } else { "engine" })
}

/// `ProseCommand::Undo` for a variant of a listed command type.
fn command(tcx: TyCtxt<'_>, variant: DefId) -> Option<String> {
    let owner = tcx.parent(variant);
    let name = tcx.opt_item_name(owner)?;
    is_command(tcx, owner).then(|| format!("{name}::{}", tcx.item_name(variant)))
}

/// Whether a type is one [`COMMANDS`] names.
pub fn is_command(tcx: TyCtxt<'_>, ty: DefId) -> bool {
    let krate = tcx.crate_name(ty.krate);
    tcx.opt_item_name(ty).is_some_and(|name| {
        COMMANDS
            .iter()
            .any(|(c, n)| *c == krate.as_str() && *n == name.as_str())
    })
}

/// The path of a function whose result holds a command, named the same way
/// from every crate. `None` for any other function, and for a method of a
/// trait: a derived `Clone` builds every variant and sends none.
fn builder(tcx: TyCtxt<'_>, function: DefId) -> Option<String> {
    let krate = tcx.crate_name(function.krate);
    if !COMMANDS.iter().any(|(c, _)| *c == krate.as_str())
        || !matches!(tcx.def_kind(function), DefKind::Fn | DefKind::AssocFn)
        || tcx.trait_impl_of_assoc(function).is_some()
    {
        return None;
    }
    let output = tcx.fn_sig(function).skip_binder().output().skip_binder();
    let holds = output.walk().any(|part| {
        part.as_type()
            .is_some_and(|ty| matches!(ty.kind(), ty::Adt(adt, _) if is_command(tcx, adt.did())))
    });
    let path = tcx.def_path(function).to_string_no_crate_verbose();
    holds.then(|| format!("{krate}{path}"))
}

impl Gate {
    /// Records each variant of a command type this unit declares.
    pub fn command_variants(&mut self, tcx: TyCtxt<'_>, def: LocalDefId) {
        if self.test {
            return;
        }
        for variant in tcx.adt_def(def).variants() {
            if let Some(name) = command(tcx, variant.def_id) {
                let at = place::position(tcx, &self.unit, tcx.def_span(variant.def_id)).at();
                self.record(&["fact", "command", &name, &at]);
            }
        }
    }

    /// Records an expression that builds a variant of a command type.
    pub fn command_built(&mut self, cx: &LateContext<'_>, expr: &hir::Expr<'_>) {
        if self.test {
            return;
        }
        let qpath = match expr.kind {
            hir::ExprKind::Path(ref qpath) => qpath,
            hir::ExprKind::Struct(qpath, ..) => qpath,
            _ => return,
        };
        let tcx = cx.tcx;
        let res = cx.typeck_results().qpath_res(qpath, expr.hir_id);
        let variant = match res {
            Res::Def(DefKind::Ctor(CtorOf::Variant, _), ctor) => Some(tcx.parent(ctor)),
            Res::Def(DefKind::Variant, variant) => Some(variant),
            _ => None,
        };
        let built = variant.and_then(|variant| command(tcx, variant));
        let called = match res {
            Res::Def(DefKind::Fn | DefKind::AssocFn, function) => builder(tcx, function),
            _ => None,
        };
        if built.is_none() && called.is_none() {
            return;
        }
        let at = place::position(tcx, &self.unit, expr.span);
        let files = shown_paths(&self.unit.cwd, &at.path);
        let Some(side) = files.iter().find_map(|f| side(f)) else {
            return;
        };
        if side != MESSAGE {
            if let Some(name) = built {
                self.record(&["fact", "command-built", &format!("{name} {side}"), &at.at()]);
            }
            if let Some(path) = called {
                self.record(&[
                    "fact",
                    "command-called",
                    &format!("{path} {side}"),
                    &at.at(),
                ]);
            }
        } else if let Some(name) = built
            && let Some(path) = builder(tcx, tcx.hir_enclosing_body_owner(expr.hir_id).to_def_id())
        {
            self.record(&[
                "fact",
                "command-helper",
                &format!("{name} {path}"),
                &at.at(),
            ]);
        }
    }
}
