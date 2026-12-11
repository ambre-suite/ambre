//! The checks of the launcher (`ARCH-007`, `ARCH-010`, `ARCH-014`, `BUS-035`).
//! They read the start of the Logic runtime, the frame loop and its relay, the
//! fatal latch and the outbox.

use super::*;

impl Gate {
    /// `BUS-035`, `BUS-036`, `ARCH-007`, `ARCH-010`, `ARCH-014`: the
    /// launcher's wiring.
    pub(super) fn launcher_expr<'tcx>(
        &mut self,
        cx: &LateContext<'tcx>,
        expr: &'tcx hir::Expr<'tcx>,
    ) {
        let tcx = cx.tcx;
        let typeck = cx.typeck_results();
        if let hir::ExprKind::Path(ref qpath) = expr.kind
            && let Res::Def(DefKind::Fn, def) = typeck.qpath_res(qpath, expr.hir_id)
            && tcx.crate_name(def.krate).as_str() == "ambre_logic"
            && tcx.item_name(def).as_str() == "run"
            && tcx.opt_parent(def).is_some_and(|p| {
                // The crate root re-exports `run` from its `entry` module.
                p.is_crate_root()
                    || (tcx.item_name(p).as_str() == "entry"
                        && tcx.opt_parent(p).is_some_and(|r| r.is_crate_root()))
            })
        {
            // A start in a test counts too: one engine per session.
            self.fact(tcx, "logic-start", "-", expr.span);
        }
        if self.test {
            return;
        }
        self.outbox_expr(cx, expr);
        match expr.kind {
            hir::ExprKind::Call(func, args) => {
                let Some(callee) = path_callee(typeck, func) else {
                    return;
                };
                let reach = reached(tcx, callee);
                if reach.krate == "std" && reach.name == "set_hook" {
                    let latched = args.iter().any(|a| calls(tcx, a, &|d| fatal(tcx, d)));
                    self.latch(tcx, "panic-hook", latched, expr.span);
                }
                if reach.krate == "ambre_canvas" && reach.name == "drive_frame" {
                    self.frame_loop(cx, expr, args);
                }
            }
            hir::ExprKind::MethodCall(seg, recv, args, _)
                if seg.ident.as_str() == "set_onerror" =>
            {
                let worker = head(tcx, peeled(tcx, typeck.expr_ty(recv)))
                    .is_some_and(|(n, k)| n == "Worker" && k == "web_sys");
                if worker {
                    let latched = args.iter().any(|a| calls(tcx, a, &|d| fatal(tcx, d)));
                    self.latch(tcx, "worker-error", latched, expr.span);
                }
            }
            _ => {}
        }
    }

    /// Records a failure path and whether it latches the fatal screen, and
    /// refuses one that does not (`ARCH-014`).
    fn latch(&mut self, tcx: TyCtxt<'_>, path: &str, latched: bool, span: Span) {
        self.fact(tcx, path, if latched { "latched" } else { "open" }, span);
        if !latched {
            self.wired(
                tcx,
                span,
                "ARCH-014",
                &format!("a {path} waits on a queue: it never calls `ambre_canvas::signal_fatal`"),
            );
        }
    }

    /// `ARCH-007`: a frame loop runs a relay the function around it takes as
    /// a parameter. The call sites of that function are read once the unit
    /// is read, in [`Gate::frame_relays`].
    fn frame_loop<'tcx>(
        &mut self,
        cx: &LateContext<'tcx>,
        expr: &'tcx hir::Expr<'tcx>,
        args: &'tcx [hir::Expr<'tcx>],
    ) {
        let tcx = cx.tcx;
        let typeck = cx.typeck_results();
        let at = place::position(tcx, &self.unit, expr.span).at();
        let function = cx
            .enclosing_body
            .map(|b| tcx.typeck_root_def_id(tcx.hir_body_owner_def_id(b).to_def_id()));
        let relay = args.get(1).and_then(|r| closure_of(tcx, r));
        let parameter = function.zip(relay).and_then(|(function, relay)| {
            let inputs = tcx
                .fn_sig(function)
                .instantiate_identity()
                .skip_normalization()
                .skip_binder();
            let params: Vec<u32> = called_params(typeck, relay);
            inputs
                .inputs()
                .iter()
                .position(|i| matches!(i.kind(), ty::Param(p) if params.contains(&p.index)))
                .map(|index| (function, index))
        });
        match parameter {
            Some((function, parameter)) => self.frame_loops.push(FrameLoop {
                function,
                parameter,
                at,
            }),
            None => self.wired(
                tcx,
                expr.span,
                "ARCH-007",
                "the frame loop runs no relay the launcher passes in",
            ),
        }
    }

    /// `BUS-035`, `BUS-036`: the raw end of the UI to Logic queue moves into
    /// the outbox where it is made. The relay flushes the outbox, and tells
    /// the user of its refusal.
    fn outbox_expr<'tcx>(&mut self, cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) {
        let tcx = cx.tcx;
        let typeck = cx.typeck_results();
        let ty = peeled(tcx, typeck.expr_ty(expr));
        if instance(tcx, ty, "ambre_bus", "Sender", "LogicCommand")
            && !self.in_file(tcx, expr.span, |f| f == SHELL_OUTBOX)
        {
            let moved = matches!(expr.kind, hir::ExprKind::Path(_))
                && matches!(
                    tcx.parent_hir_node(expr.hir_id),
                    hir::Node::Expr(hir::Expr { kind: hir::ExprKind::Call(func, _), .. })
                        if path_callee(typeck, func).is_some_and(|d| outbox_new(tcx, d))
                );
            if moved {
                self.fact(tcx, "outbox-move", "-", expr.span);
            } else {
                self.wired(
                    tcx,
                    expr.span,
                    "BUS-035",
                    "the raw UI to Logic sender is used past its outbox",
                );
            }
        }
        match expr.kind {
            hir::ExprKind::Call(func, _) => {
                if let Some(callee) = path_callee(typeck, func)
                    && reached(tcx, callee).name == "to_worker"
                    && tcx.crate_name(callee.krate).as_str() == "ambre_bus"
                    && typeck
                        .node_args(func.hir_id)
                        .types()
                        .next()
                        .and_then(|a| head(tcx, a))
                        .is_some_and(|(n, _)| n == "LogicCommand")
                {
                    self.fact(tcx, "ui-queue", "-", expr.span);
                }
            }
            hir::ExprKind::MethodCall(seg, recv, ..) => {
                let name = seg.ident.as_str();
                let outbox = head(tcx, peeled(tcx, typeck.expr_ty(recv)))
                    .is_some_and(|(n, k)| n == "ShellOutbox" && k == "ambre_app");
                if outbox && (name == "flush" || name == "take_refusal") {
                    self.fact(tcx, &format!("outbox-{name}"), "-", expr.span);
                }
            }
            _ => {}
        }
    }

    /// Once the unit is read, reads each call site of a frame loop's
    /// function. It refuses one whose relay does not drain the Logic to Sync
    /// queue, and records each one that does (`ARCH-007`).
    pub fn frame_relays(&mut self, tcx: TyCtxt<'_>) {
        let loops = std::mem::take(&mut self.frame_loops);
        if loops.is_empty() {
            return;
        }
        let mut sites: BTreeMap<String, (bool, Span)> = BTreeMap::new();
        for owner in tcx.hir_body_owners() {
            if tcx.is_typeck_child(owner.to_def_id()) {
                continue;
            }
            let typeck = tcx.typeck(owner);
            let body = tcx.hir_body_owned_by(owner);
            let mut found = Vec::new();
            collect_calls(tcx, typeck, body.value, &loops, &mut found);
            for (span, drains) in found {
                let at = place::position(tcx, &self.unit, span).at();
                sites.insert(at, (drains, span));
            }
        }
        if sites.is_empty() {
            for frame in &loops {
                self.refuse(
                    "boundary",
                    format!(
                        "{}: no call passes the frame loop a relay (ARCH-007)",
                        frame.at
                    ),
                );
            }
        }
        for (drains, span) in sites.into_values() {
            if drains {
                self.fact(tcx, "frame-relay", "drains", span);
            } else {
                self.wired(
                    tcx,
                    span,
                    "ARCH-007",
                    "the relay does not drain the Logic to Sync queue",
                );
            }
        }
    }
}
