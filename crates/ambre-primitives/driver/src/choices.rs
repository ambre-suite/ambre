//! The values a command carries and the events an application sends, with the
//! code that builds or reads each (`ARCH-153`).
//!
//! `commands.rs` sees that a view builds `ToileCommand::CreateElement`. It does
//! not see that no control ever asks for a triangle. This module records each
//! variant of each enum a command reaches through its fields, and each
//! expression that builds one. It records too each event and each arm that
//! reads one. The judge joins them.
//!
//! What builds no control:
//!
//! * a pattern, and an operand of `==` or `!=`, which read a value;
//! * a derived impl, which copies one;
//! * an arm that turns one value into another. The control is the one that
//!   builds the first value, so the driver records the pair and the judge
//!   follows it. An arm over an event so leads to no control.
//!
//! A flag is built whole: `Weight::from_bool(on)` gives both its values. A
//! default counts too: `terms.pick(toggle, on)` gives the default of the type
//! while the toggle is off, and no view writes that value.

use std::collections::BTreeSet;

use rustc_hir as hir;
use rustc_hir::def::{CtorOf, DefKind, Res};
use rustc_hir::def_id::{DefId, LocalDefId};
use rustc_lint::LateContext;
use rustc_middle::ty::{self, Ty, TyCtxt};
use rustc_span::{Span, sym};

use crate::Gate;
use crate::bounds::view_module;
use crate::checks::shown_paths;
use crate::commands::is_command;
use crate::place;

/// The events the page receives, each with the crate that declares it.
const EVENTS: &[(&str, &str)] = &[
    ("ambre_bus", "UiEvent"),
    ("ambre_murmure", "MurmureEvent"),
    ("ambre_prose", "ProseEvent"),
    ("ambre_toile", "ToileEvent"),
    ("ambre_trame", "TrameEvent"),
];

/// The view code every application shares: the launcher, the chrome and the
/// panel of a chart.
const SHARED: &[&str] = &[
    "crates/ambre-app/src/",
    "crates/ambre-chart-panel/src/",
    "crates/ambre-chrome/src/",
];

/// The side of code that holds no control: an engine, a message module, a
/// crate under the applications.
const NO_VIEW: &str = "none";

fn ours(tcx: TyCtxt<'_>, def: DefId) -> bool {
    tcx.crate_name(def.krate).as_str().starts_with("ambre_")
}

/// `ShapeKind::Rect` for a variant.
fn short(tcx: TyCtxt<'_>, variant: DefId) -> String {
    format!(
        "{}::{}",
        tcx.item_name(tcx.parent(variant)),
        tcx.item_name(variant)
    )
}

/// The path of a function or a constant, the same from every crate.
fn path(tcx: TyCtxt<'_>, def: DefId) -> String {
    let path = tcx.def_path(def).to_string_no_crate_verbose();
    format!("{}{path}", tcx.crate_name(def.krate))
}

/// The variant of ours a path resolves to.
fn variant_of(tcx: TyCtxt<'_>, res: Res) -> Option<DefId> {
    match res {
        Res::Def(DefKind::Ctor(CtorOf::Variant, _), ctor) => Some(tcx.parent(ctor)),
        Res::Def(DefKind::Variant, variant) => Some(variant),
        _ => None,
    }
    .filter(|variant| ours(tcx, *variant))
}

/// Adds the enums of ours that `ty` reaches through its fields.
fn enums<'tcx>(
    tcx: TyCtxt<'tcx>,
    ty: Ty<'tcx>,
    seen: &mut BTreeSet<String>,
    found: &mut Vec<DefId>,
) {
    for part in ty.walk() {
        let Some(ty::Adt(adt, args)) = part.as_type().map(|ty| ty.kind()) else {
            continue;
        };
        // The arguments of the type are part of its name: the fields of a
        // generic type reach other enums under other arguments.
        if !ours(tcx, adt.did()) || !seen.insert(format!("{part}")) {
            continue;
        }
        if adt.is_enum() && !found.contains(&adt.did()) {
            found.push(adt.did());
        }
        for field in adt.all_fields() {
            enums(tcx, field.ty(tcx, *args).skip_normalization(), seen, found);
        }
    }
}

/// Whether a function or a constant gives a type of ours, whole or inside
/// another type. No other one hands a value to the view that uses it.
fn gives(tcx: TyCtxt<'_>, holder: DefId) -> bool {
    let ty = match tcx.def_kind(holder) {
        DefKind::Fn | DefKind::AssocFn => tcx.fn_sig(holder).skip_binder().output().skip_binder(),
        _ => tcx.type_of(holder).skip_binder(),
    };
    ty.walk().any(|part| {
        part.as_type().is_some_and(|ty| {
            matches!(ty.kind(), ty::Adt(adt, _) if ours(tcx, adt.did()))
                || matches!(ty.kind(), ty::Param(_) | ty::Alias(..))
        })
    })
}

/// The two values of the flag a call of `from_bool` gives (`ambre_core::Flag`).
fn flag(cx: &LateContext<'_>, expr: &hir::Expr<'_>, called: DefId) -> Vec<DefId> {
    if cx.tcx.item_name(called).as_str() != "from_bool" {
        return Vec::new();
    }
    let ty = cx.typeck_results().expr_ty(expr);
    let given = match ty.kind() {
        ty::FnDef(..) => ty.fn_sig(cx.tcx).output().skip_binder(),
        _ => ty,
    };
    match given.kind() {
        ty::Adt(adt, _) if adt.is_enum() => adt.variants().iter().map(|v| v.def_id).collect(),
        _ => Vec::new(),
    }
}

/// The enum of ours whose default a call may give: the function returns a
/// parameter of its own that it bounds by `Default`. A `clone` returns one it
/// does not bound, so it gives no default.
fn defaulted(cx: &LateContext<'_>, expr: &hir::Expr<'_>, called: DefId) -> Option<DefId> {
    let tcx = cx.tcx;
    let function = matches!(tcx.def_kind(called), DefKind::Fn | DefKind::AssocFn);
    let own = ours(tcx, called)
        || tcx
            .trait_of_assoc(called)
            .is_some_and(|of| tcx.is_diagnostic_item(sym::Default, of));
    if !function || !own {
        return None;
    }
    let declared = tcx.fn_sig(called).skip_binder().output().skip_binder();
    if !matches!(declared.kind(), ty::Param(_)) {
        return None;
    }
    let bounds = tcx.clauses_of(called).instantiate_identity(tcx).clauses;
    let bounded = bounds.into_iter().any(|bound| {
        bound.as_trait_clause().is_some_and(|bound| {
            tcx.is_diagnostic_item(sym::Default, bound.def_id())
                && bound.self_ty().skip_binder() == declared
        })
    });
    let ty = cx.typeck_results().expr_ty(expr);
    let given = match ty.kind() {
        ty::FnDef(..) => ty.fn_sig(tcx).output().skip_binder(),
        _ => ty,
    };
    match given.kind() {
        ty::Adt(adt, _) if bounded && adt.is_enum() && ours(tcx, adt.did()) => Some(adt.did()),
        _ => None,
    }
}

/// Whether `expr` stands in the `Default` impl of a type.
fn in_default(tcx: TyCtxt<'_>, expr: &hir::Expr<'_>) -> bool {
    let owner = tcx.hir_enclosing_body_owner(expr.hir_id).to_def_id();
    tcx.trait_impl_of_assoc(owner).is_some_and(|imp| {
        tcx.is_diagnostic_item(sym::Default, tcx.impl_trait_ref(imp).skip_binder().def_id)
    })
}

/// Whether the body that holds `expr` is a derived impl.
fn derived(tcx: TyCtxt<'_>, expr: &hir::Expr<'_>) -> bool {
    let owner = tcx.hir_enclosing_body_owner(expr.hir_id).to_def_id();
    tcx.trait_impl_of_assoc(owner)
        .is_some_and(|imp| tcx.is_automatically_derived(imp))
}

/// Whether `expr` is an operand of `==` or `!=`, itself or as the argument of
/// a call that is one.
fn compared(tcx: TyCtxt<'_>, expr: &hir::Expr<'_>) -> bool {
    for (_, node) in tcx.hir_parent_iter(expr.hir_id) {
        let hir::Node::Expr(up) = node else {
            return false;
        };
        match up.kind {
            hir::ExprKind::AddrOf(..) | hir::ExprKind::Call(..) | hir::ExprKind::DropTemps(..) => {}
            hir::ExprKind::Binary(op, ..) => {
                return matches!(op.node, hir::BinOpKind::Eq | hir::BinOpKind::Ne);
            }
            _ => return false,
        }
    }
    false
}

/// The pattern of the arm whose value is `expr`, itself, in a constructor or
/// at the end of a block.
fn arm_of<'tcx>(tcx: TyCtxt<'tcx>, expr: &hir::Expr<'_>) -> Option<&'tcx hir::Pat<'tcx>> {
    let mut below = expr.hir_id;
    for (id, node) in tcx.hir_parent_iter(expr.hir_id) {
        match node {
            hir::Node::Expr(up) => match up.kind {
                hir::ExprKind::Call(..)
                | hir::ExprKind::DropTemps(..)
                | hir::ExprKind::Block(..) => {}
                _ => return None,
            },
            hir::Node::Block(block) if block.expr.is_some_and(|end| end.hir_id == below) => {}
            hir::Node::Arm(arm) => return (arm.body.hir_id == below).then_some(arm.pat),
            _ => return None,
        }
        below = id;
    }
    None
}

/// Whether the arm that holds `pat` does nothing.
fn dropped(tcx: TyCtxt<'_>, pat: &hir::Pat<'_>) -> bool {
    for (_, node) in tcx.hir_parent_iter(pat.hir_id) {
        match node {
            hir::Node::Pat(_) | hir::Node::PatField(_) => {}
            hir::Node::Arm(arm) => {
                return match arm.body.kind {
                    hir::ExprKind::Block(block, _) => {
                        block.stmts.is_empty() && block.expr.is_none()
                    }
                    hir::ExprKind::Tup([]) => true,
                    _ => false,
                };
            }
            _ => return false,
        }
    }
    false
}

/// The variant of ours a pattern names at its head.
fn named(cx: &LateContext<'_>, pat: &hir::Pat<'_>) -> Option<DefId> {
    let (qpath, id) = match pat.kind {
        hir::PatKind::Struct(ref qpath, ..) | hir::PatKind::TupleStruct(ref qpath, ..) => {
            (qpath, pat.hir_id)
        }
        hir::PatKind::Expr(hir::PatExpr {
            kind: hir::PatExprKind::Path(qpath),
            hir_id,
            ..
        }) => (qpath, *hir_id),
        _ => return None,
    };
    variant_of(cx.tcx, cx.typeck_results().qpath_res(qpath, id))
}

/// The variants each alternative of an arm names.
fn alternatives(cx: &LateContext<'_>, pat: &hir::Pat<'_>) -> Vec<Vec<DefId>> {
    let each = match pat.kind {
        hir::PatKind::Or(pats) => pats.iter().collect(),
        _ => vec![pat],
    };
    each.into_iter()
        .map(|pat| {
            let mut found = Vec::new();
            pat.walk(|part| {
                found.extend(named(cx, part));
                true
            });
            found
        })
        .collect()
}

impl Gate {
    /// Records the values each variant of a command carries, and the variants
    /// of an event.
    pub fn choices(&mut self, tcx: TyCtxt<'_>, def: LocalDefId) {
        if self.test {
            return;
        }
        let owner = def.to_def_id();
        let krate = tcx.crate_name(owner.krate);
        let name = tcx.item_name(owner);
        let event = EVENTS
            .iter()
            .any(|(c, n)| *c == krate.as_str() && *n == name.as_str());
        if !event && !is_command(tcx, owner) {
            return;
        }
        let args = ty::GenericArgs::identity_for_item(tcx, owner);
        for variant in tcx.adt_def(def).variants() {
            let from = short(tcx, variant.def_id);
            let at = place::position(tcx, &self.unit, tcx.def_span(variant.def_id)).at();
            if event {
                self.record(&["fact", "event", &from, &at]);
                continue;
            }
            let mut found = Vec::new();
            let mut seen = BTreeSet::new();
            for field in &variant.fields {
                let ty = field.ty(tcx, args).skip_normalization();
                enums(tcx, ty, &mut seen, &mut found);
            }
            for value in found.iter().flat_map(|did| tcx.adt_def(*did).variants()) {
                let value = short(tcx, value.def_id);
                self.record(&["fact", "choice", &format!("{value} {from}"), &at]);
            }
        }
    }

    /// The application whose view holds `span`, `shared` for the launcher and
    /// the chrome, or [`NO_VIEW`].
    fn page(&self, tcx: TyCtxt<'_>, span: Span) -> String {
        let at = place::position(tcx, &self.unit, span);
        for f in shown_paths(&self.unit.cwd, &at.path) {
            if SHARED.iter().any(|dir| f.starts_with(dir)) {
                return "shared".to_owned();
            }
            if view_module(&f)
                && let Some((app, _)) = f
                    .strip_prefix("crates/ambre-")
                    .and_then(|rest| rest.split_once('/'))
            {
                return app.to_owned();
            }
        }
        NO_VIEW.to_owned()
    }

    /// Records an expression that builds a value, and the use of a function or
    /// a constant that may hold one.
    pub fn choice_built(&mut self, cx: &LateContext<'_>, expr: &hir::Expr<'_>) {
        if self.test {
            return;
        }
        let tcx = cx.tcx;
        let typeck = cx.typeck_results();
        let res = match expr.kind {
            hir::ExprKind::Path(ref qpath) => typeck.qpath_res(qpath, expr.hir_id),
            hir::ExprKind::Struct(qpath, ..) => typeck.qpath_res(qpath, expr.hir_id),
            hir::ExprKind::MethodCall(..) => typeck
                .type_dependent_def_id(expr.hir_id)
                .map_or(Res::Err, |def| Res::Def(DefKind::AssocFn, def)),
            _ => return,
        };
        if let Some(variant) = variant_of(tcx, res) {
            if in_default(tcx, expr) {
                self.record(&["fact", "choice-default", &short(tcx, variant), "-"]);
            }
            if !derived(tcx, expr) && !compared(tcx, expr) {
                self.value(cx, expr, variant);
            }
            return;
        }
        if let Res::Def(_, called) = res
            && let Some(given) = defaulted(cx, expr, called)
        {
            let page = self.page(tcx, expr.span);
            let fallback = format!("{} {page}", tcx.item_name(given));
            self.record(&["fact", "choice-fallback", &fallback, "-"]);
        }
        if let Res::Def(
            DefKind::Fn
            | DefKind::AssocFn
            | DefKind::Const
            | DefKind::AssocConst
            | DefKind::Static { .. },
            holder,
        ) = res
            && ours(tcx, holder)
            && gives(tcx, holder)
        {
            let page = self.page(tcx, expr.span);
            if page != NO_VIEW {
                for value in flag(cx, expr, holder) {
                    let built = format!("{} {page}", short(tcx, value));
                    self.record(&["fact", "choice-built", &built, "-"]);
                }
                let used = format!("{} {page}", path(tcx, holder));
                self.record(&["fact", "choice-used", &used, "-"]);
            }
        }
    }

    /// Records one value built by `expr`.
    fn value(&mut self, cx: &LateContext<'_>, expr: &hir::Expr<'_>, variant: DefId) {
        let tcx = cx.tcx;
        let page = self.page(tcx, expr.span);
        let name = short(tcx, variant);
        if page == NO_VIEW {
            let holder = tcx.hir_enclosing_body_owner(expr.hir_id).to_def_id();
            let held = format!("{name} {}", path(tcx, holder));
            self.record(&["fact", "choice-held", &held, "-"]);
        }
        let mut sources = Vec::new();
        if let Some(pat) = arm_of(tcx, expr) {
            sources = alternatives(cx, pat);
        }
        // A step from one value of a type to the next is a control of its own.
        let step = |from: &Vec<DefId>| {
            from.is_empty() || from.iter().any(|v| tcx.parent(*v) == tcx.parent(variant))
        };
        if sources.iter().all(step) {
            let built = format!("{name} {page}");
            self.record(&["fact", "choice-built", &built, "-"]);
            return;
        }
        for from in sources {
            let from: Vec<String> = from.into_iter().map(|v| short(tcx, v)).collect();
            let mapped = format!("{name} {page} {}", from.join(" "));
            self.record(&["fact", "choice-mapped", &mapped, "-"]);
        }
    }

    /// Records an arm that reads a variant of an event and does something.
    pub fn event_read(&mut self, cx: &LateContext<'_>, pat: &hir::Pat<'_>) {
        if self.test {
            return;
        }
        let tcx = cx.tcx;
        let Some(variant) = named(cx, pat) else {
            return;
        };
        let owner = tcx.parent(variant);
        let krate = tcx.crate_name(owner.krate);
        let name = tcx.item_name(owner);
        if !EVENTS
            .iter()
            .any(|(c, n)| *c == krate.as_str() && *n == name.as_str())
            || dropped(tcx, pat)
        {
            return;
        }
        let read = format!("{} {}", short(tcx, variant), self.page(tcx, pat.span));
        self.record(&["fact", "event-read", &read, "-"]);
    }
}
