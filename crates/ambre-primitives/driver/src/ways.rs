//! What each command of the page is called, and which code shows it
//! (`ARCH-154`).
//!
//! A command table gives a name, a chord and a home. It does not prove that a
//! control stands in that home. So this module records two things. Each entry
//! of a table of commands or properties, evaluated by the compiler: a chord a
//! function builds reads as the page reads it. And each place of the page code
//! that names one, with its file and its item. The judge knows which place is a
//! menu and which is a bar.
//!
//! A pattern reads an id and shows nothing. A comparison may show one:
//! `COMMANDS.iter().find(|c| c.id == SEARCH)` gives the button its name.

use rustc_hir as hir;
use rustc_hir::def::{DefKind, Res};
use rustc_hir::def_id::{DefId, LocalDefId};
use rustc_lint::LateContext;
use rustc_middle::mir::interpret::GlobalId;
use rustc_middle::ty::{self, Ty, TyCtxt};
use rustc_span::DUMMY_SP;

use crate::Gate;
use crate::bounds::application_source;
use crate::checks::shown_paths;
use crate::place;

/// The mark between two parts of a fact. No title holds it.
const MARK: &str = " | ";

/// The launcher, which holds the shell of every application.
const LAUNCHER: &str = "crates/ambre-app/src/";

/// The value of a constant with no generic parameter, as the compiler
/// evaluates it.
fn value(tcx: TyCtxt<'_>, constant: DefId) -> Option<ty::Value<'_>> {
    if tcx.generics_of(constant).requires_monomorphization(tcx) {
        return None;
    }
    let cid = GlobalId {
        instance: ty::Instance::mono(tcx, constant),
        promoted: None,
    };
    let env = ty::TypingEnv::fully_monomorphized();
    let tree = tcx.const_eval_global_id_for_typeck(env, cid, DUMMY_SP);
    Some(ty::Value {
        ty: tcx
            .type_of(constant)
            .instantiate_identity()
            .skip_normalization(),
        valtree: tree.ok()?.ok()?,
    })
}

/// The name of the variant a value holds, and its fields by name.
fn parts<'tcx>(
    tcx: TyCtxt<'tcx>,
    value: ty::Value<'tcx>,
) -> Option<(String, Vec<(String, ty::Value<'tcx>)>)> {
    let ty::Adt(adt, _) = value.ty.kind() else {
        return None;
    };
    let held = value.destructure_adt_const();
    let variant = adt.variant(held.variant);
    let fields = variant
        .fields
        .iter()
        .zip(held.fields)
        .filter_map(|(f, held)| {
            let name = tcx.item_name(f.did).to_string();
            held.try_to_value().map(|held| (name, held))
        });
    Some((variant.name.to_string(), fields.collect()))
}

fn field<'tcx>(tcx: TyCtxt<'tcx>, value: ty::Value<'tcx>, name: &str) -> Option<ty::Value<'tcx>> {
    let (_, fields) = parts(tcx, value)?;
    fields.into_iter().find(|(n, _)| n == name).map(|(_, v)| v)
}

fn text<'tcx>(tcx: TyCtxt<'tcx>, value: ty::Value<'tcx>) -> Option<String> {
    let bytes = value.try_to_raw_bytes(tcx)?;
    String::from_utf8(bytes.to_vec()).ok()
}

fn bits<'tcx>(tcx: TyCtxt<'tcx>, value: ty::Value<'tcx>) -> Option<u128> {
    value.try_to_bits(tcx, ty::TypingEnv::fully_monomorphized())
}

/// The text of a `StaticKey`.
fn key<'tcx>(tcx: TyCtxt<'tcx>, value: ty::Value<'tcx>) -> Option<String> {
    text(tcx, field(tcx, value, "text")?)
}

/// The words of a title in English.
fn words<'tcx>(tcx: TyCtxt<'tcx>, value: ty::Value<'tcx>) -> Option<String> {
    text(tcx, field(tcx, value, "en")?)
}

/// `5 Char z`: the modifiers of a chord, the variant of its key and what the
/// key holds.
fn chord<'tcx>(tcx: TyCtxt<'tcx>, value: ty::Value<'tcx>) -> Option<String> {
    let mods = bits(tcx, field(tcx, field(tcx, value, "mods")?, "bits")?)?;
    let (key, held) = parts(tcx, field(tcx, value, "key")?)?;
    let Some((_, held)) = held.first() else {
        return Some(format!("{mods} {key}"));
    };
    let (variant, inner) = parts(tcx, *held)?;
    let Some((_, inner)) = inner.first() else {
        return Some(format!("{mods} {key} {variant}"));
    };
    let code = bits(tcx, *inner)?;
    let held = match inner.ty.kind() {
        ty::Char => char::from_u32(u32::try_from(code).ok()?)?.to_string(),
        _ => code.to_string(),
    };
    Some(format!("{mods} {key} {held}"))
}

/// Whether `ty` is the type `name` of `krate`.
fn is(tcx: TyCtxt<'_>, ty: Ty<'_>, krate: &str, name: &str) -> bool {
    matches!(ty.kind(), ty::Adt(adt, _)
        if tcx.crate_name(adt.did().krate).as_str() == krate
            && tcx.item_name(adt.did()).as_str() == name)
}

/// `command` or `property` for a table of either.
fn table(tcx: TyCtxt<'_>, ty: Ty<'_>) -> Option<&'static str> {
    let ty::Ref(_, inner, _) = ty.kind() else {
        return None;
    };
    let ty::Slice(entry) = inner.kind() else {
        return None;
    };
    let of = |name| is(tcx, *entry, "ambre_commands", name);
    match (of("Command"), of("Property")) {
        (true, _) => Some("command"),
        (_, true) => Some("property"),
        _ => None,
    }
}

/// Whether `ty` is the id of a command or of a property.
fn is_id(tcx: TyCtxt<'_>, ty: Ty<'_>) -> bool {
    let ty::Adt(_, args) = ty.kind() else {
        return false;
    };
    is(tcx, ty, "ambre_core", "StaticKey")
        && args.types().any(|kind| {
            is(tcx, kind, "ambre_core", "Commands") || is(tcx, kind, "ambre_core", "Properties")
        })
}

/// Whether `ty` is one command, one property or a table of either.
fn describes(tcx: TyCtxt<'_>, ty: Ty<'_>) -> bool {
    table(tcx, ty).is_some()
        || is(tcx, ty, "ambre_commands", "Command")
        || is(tcx, ty, "ambre_commands", "Property")
}

/// The type of a constant or of a static, `None` for any other holder.
fn constant(tcx: TyCtxt<'_>, holder: DefId) -> Option<Ty<'_>> {
    matches!(
        tcx.def_kind(holder),
        DefKind::Const | DefKind::Static { .. }
    )
    .then(|| {
        tcx.type_of(holder)
            .instantiate_identity()
            .skip_normalization()
    })
}

/// The id an expression names: a constant that is one, a constant that
/// describes a command, or an id a list writes in place.
fn named(cx: &LateContext<'_>, expr: &hir::Expr<'_>) -> Option<String> {
    let tcx = cx.tcx;
    let ty = cx.typeck_results().expr_ty(expr);
    match expr.kind {
        hir::ExprKind::Path(ref path) => {
            let res = cx.typeck_results().qpath_res(path, expr.hir_id);
            let Res::Def(DefKind::Const | DefKind::AssocConst, def) = res else {
                return None;
            };
            if is_id(tcx, ty) {
                key(tcx, value(tcx, def)?)
            } else if describes(tcx, ty) && table(tcx, ty).is_none() {
                key(tcx, field(tcx, value(tcx, def)?, "id")?)
            } else {
                None
            }
        }
        hir::ExprKind::Call(_, [said]) if is_id(tcx, ty) => {
            let hir::ExprKind::Lit(lit) = said.kind else {
                return None;
            };
            lit.node.str().map(|text| text.to_string())
        }
        _ => None,
    }
}

/// One entry of a table: its id, its title, its home, then each trigger.
fn entry<'tcx>(tcx: TyCtxt<'tcx>, entry: ty::Value<'tcx>) -> Option<String> {
    let mut shown = vec![
        key(tcx, field(tcx, entry, "id")?)?,
        words(tcx, field(tcx, entry, "title")?)?,
    ];
    let Some(home) = field(tcx, entry, "home") else {
        return Some(shown.join(MARK));
    };
    shown.push(parts(tcx, home)?.0);
    for binding in field(tcx, entry, "keybindings")?.try_to_branch()? {
        shown.push(chord(tcx, binding.try_to_value()?)?);
    }
    let (trigger, held) = parts(tcx, field(tcx, entry, "trigger")?)?;
    match (trigger.as_str(), held.first()) {
        ("TwoStep", Some((_, steps))) => {
            let first = chord(tcx, field(tcx, *steps, "first")?)?;
            let then = chord(tcx, field(tcx, *steps, "then")?)?;
            shown.push(format!("{first} then {then}"));
        }
        ("Slash", Some((_, said))) => shown.push(format!("slash {}", words(tcx, *said)?)),
        _ => {}
    }
    Some(shown.join(MARK))
}

impl Gate {
    /// The file of a span, `None` out of the applications and the launcher. The
    /// gate compiles no other crate, so a place there would come and go.
    fn page_file(&self, tcx: TyCtxt<'_>, span: rustc_span::Span) -> Option<String> {
        let at = place::position(tcx, &self.unit, span);
        shown_paths(&self.unit.cwd, &at.path)
            .into_iter()
            .find(|f| f.starts_with(LAUNCHER) || application_source(f).is_some())
    }

    /// Records each entry of a table of commands or properties. An entry the
    /// compiler does not evaluate is recorded as unread, and the judge refuses.
    pub fn way_table(&mut self, tcx: TyCtxt<'_>, def: LocalDefId) {
        if self.test {
            return;
        }
        let ty = tcx.type_of(def).instantiate_identity().skip_normalization();
        let Some(kind) = table(tcx, ty) else {
            return;
        };
        if self.page_file(tcx, tcx.def_span(def)).is_none() {
            return;
        }
        let at = place::position(tcx, &self.unit, tcx.def_span(def)).at();
        let entries = value(tcx, def.to_def_id()).and_then(ty::Value::try_to_branch);
        for held in entries.unwrap_or_default() {
            match held.try_to_value().and_then(|held| entry(tcx, held)) {
                Some(entry) => {
                    let entry = format!("{}{MARK}{entry}", tcx.item_name(def));
                    self.record(&["fact", &format!("way-{kind}"), &entry, &at]);
                }
                None => self.record(&["fact", "way-unread", &tcx.def_path_str(def), &at]),
            }
        }
        if entries.is_none() {
            self.record(&["fact", "way-unread", &tcx.def_path_str(def), &at]);
        }
    }

    /// Records a place that names the id of a command or of a property.
    pub fn way_shown(&mut self, cx: &LateContext<'_>, expr: &hir::Expr<'_>) {
        if self.test {
            return;
        }
        let tcx = cx.tcx;
        let holder = tcx.typeck_root_def_id(tcx.hir_enclosing_body_owner(expr.hir_id).to_def_id());
        let declares = |ty| is_id(tcx, ty) || describes(tcx, ty);
        if constant(tcx, holder).is_some_and(declares) {
            return;
        }
        let Some(id) = named(cx, expr) else {
            return;
        };
        let Some(file) = self.page_file(tcx, expr.span) else {
            return;
        };
        // A constant that lists its ids by field, as the file menu does, gives
        // each field its place.
        let mut item = tcx
            .opt_item_name(holder)
            .map_or_else(String::new, |n| n.to_string());
        if constant(tcx, holder).is_some() {
            let list = tcx
                .hir_parent_iter(expr.hir_id)
                .filter_map(|(_, node)| match node {
                    hir::Node::ExprField(field) => Some(field.ident.name),
                    _ => None,
                });
            if let Some(field) = list.last() {
                item = format!("{item}.{field}");
            }
        }
        let at = place::position(tcx, &self.unit, expr.span).at();
        self.record(&[
            "fact",
            "way-shown",
            &format!("{id}{MARK}{file}#{item}"),
            &at,
        ]);
    }
}
