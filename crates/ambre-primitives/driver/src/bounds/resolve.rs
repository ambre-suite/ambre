//! What a definition reaches, read off the compiler: its crate, its owner
//! type, its modules, and the host macro a span came from.

use super::*;

/// What `def` reaches, as a boundary reads it.
pub fn reached(tcx: TyCtxt<'_>, def: DefId) -> Reached {
    let krate = tcx.crate_name(def.krate).to_string();
    let kind = tcx.def_kind(def);
    let name = tcx
        .opt_item_name(def)
        .map_or_else(|| krate.clone(), |n| n.to_string());
    let owner = owner(tcx, def, kind);
    let modules = tcx
        .def_path(def)
        .data
        .iter()
        .filter_map(|d| match d.data {
            rustc_hir::definitions::DefPathData::TypeNs(sym) => Some(sym.to_string()),
            _ => None,
        })
        .collect();
    Reached {
        krate,
        name,
        owner,
        modules,
        kind,
        document: false,
        via: Vec::new(),
    }
}

/// The type an item names or belongs to: the type itself, the enum of a
/// variant or the struct of a constructor. For an associated item, it is the
/// self type of its impl. `None` for an item of a trait, or no type.
pub(super) fn named_type(tcx: TyCtxt<'_>, def: DefId) -> Option<DefId> {
    match tcx.def_kind(def) {
        DefKind::Struct | DefKind::Enum | DefKind::Union => Some(def),
        DefKind::Variant | DefKind::Ctor(CtorOf::Struct, _) => tcx.opt_parent(def),
        DefKind::Ctor(CtorOf::Variant, _) => tcx.opt_parent(def).and_then(|v| tcx.opt_parent(v)),
        DefKind::AssocFn | DefKind::AssocConst | DefKind::AssocTy => {
            let parent = tcx.opt_parent(def)?;
            if !matches!(tcx.def_kind(parent), DefKind::Impl { .. }) {
                return None;
            }
            match tcx
                .type_of(parent)
                .instantiate_identity()
                .skip_normalization()
                .kind()
            {
                ty::Adt(adt, _) => Some(adt.did()),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Whether the type `adt` holds the document (`UI-THREAD-020`). It does
/// when a field, at any depth through the types of the workspace, names an
/// item of the CRDT engine other than an address. A type outside the
/// workspace is not walked: its generic arguments, which the field type
/// spells, are.
/// `seen` stops a recursive type; the frame that met it first reads the rest
/// of its fields.
pub(super) fn holds_document(tcx: TyCtxt<'_>, adt: DefId, seen: &mut FxHashSet<DefId>) -> bool {
    if !seen.insert(adt) || !tcx.crate_name(adt.krate).as_str().starts_with("ambre_") {
        return false;
    }
    let ty::Adt(def, _) = tcx
        .type_of(adt)
        .instantiate_identity()
        .skip_normalization()
        .kind()
    else {
        return false;
    };
    def.all_fields().any(|field| {
        tcx.type_of(field.did)
            .instantiate_identity()
            .skip_normalization()
            .walk()
            .filter_map(|arg| arg.as_type())
            .any(|ty| match ty.kind() {
                ty::Adt(inner, _) => {
                    let r = reached(tcx, inner.did());
                    (crdt(&r) && !address(&r)) || holds_document(tcx, inner.did(), seen)
                }
                _ => false,
            })
    })
}

/// The type, trait or enum an item belongs to, by name.
fn owner(tcx: TyCtxt<'_>, def: DefId, kind: DefKind) -> Option<String> {
    let parent = tcx.opt_parent(def)?;
    match kind {
        DefKind::AssocFn | DefKind::AssocConst | DefKind::AssocTy => match tcx.def_kind(parent) {
            DefKind::Impl { .. } => match tcx
                .type_of(parent)
                .instantiate_identity()
                .skip_normalization()
                .kind()
            {
                ty::Adt(adt, _) => Some(tcx.item_name(adt.did()).to_string()),
                ty::Foreign(foreign) => Some(tcx.item_name(*foreign).to_string()),
                _ => None,
            },
            _ => tcx.opt_item_name(parent).map(|n| n.to_string()),
        },
        DefKind::Variant => tcx.opt_item_name(parent).map(|n| n.to_string()),
        DefKind::Ctor(CtorOf::Variant, _) => tcx
            .opt_parent(parent)
            .and_then(|e| tcx.opt_item_name(e))
            .map(|n| n.to_string()),
        DefKind::Ctor(CtorOf::Struct, _) => tcx.opt_item_name(parent).map(|n| n.to_string()),
        _ => None,
    }
}

/// The built-in macros that read a file or the build host into a literal.
const HOST_MACROS: &[&str] = &["include_bytes", "include_str", "env", "option_env"];

/// The built-in macro of [`HOST_MACROS`] that wrote `span`, if one did,
/// followed through every macro call between it and the source.
pub(super) fn host_macro(span: Span) -> Option<String> {
    let mut span = span;
    while span.from_expansion() {
        let data = span.ctxt().outer_expn_data();
        // A macro carries the path its call writes: `std::include_bytes`.
        if let rustc_span::ExpnKind::Macro(_, name) = data.kind
            && HOST_MACROS.contains(&crate::wiring::last_segment(name.as_str()))
        {
            return Some(crate::wiring::last_segment(name.as_str()).to_owned());
        }
        span = data.call_site;
    }
    None
}
