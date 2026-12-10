//! The checks of the relay's logs: no payload, no identifier at the info
//! level or above, no client address (`SRV-170`, `SRV-001`, `ZK-030`, `ZK-031`).

use super::*;

impl Gate {
    /// `SRV-170`, `SRV-001`: no log line or span of the relay reads a payload,
    /// and a file that reads a payload's bytes logs nothing.
    pub(super) fn relay_expr<'tcx>(&mut self, cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) {
        let tcx = cx.tcx;
        let typeck = cx.typeck_results();
        let in_log = logged(expr.span);
        if in_log {
            let file = self.files_of(tcx, expr.span).concat();
            self.relay_files.entry(file).or_default().logs = true;
        }
        match expr.kind {
            // A value a log macro formats or records reaches it as the
            // argument of one of these calls. Its length is a `usize`, so a
            // length passes.
            hir::ExprKind::Call(func, args) if in_log => {
                let Some(callee) = path_callee(typeck, func) else {
                    return;
                };
                let reach = reached(tcx, callee);
                let formats = (reach.krate == "core"
                    && reach.owner.as_deref() == Some("Argument")
                    && reach.name.starts_with("new"))
                    || (reach.krate.starts_with("tracing")
                        && ["debug", "display"].contains(&reach.name.as_str()));
                if !formats {
                    return;
                }
                for arg in args {
                    let ty = typeck.expr_ty(arg);
                    if payload(tcx, ty) {
                        self.wired(
                            tcx,
                            arg.span,
                            "SRV-170",
                            &format!("a log line or span names a payload: `{ty}`"),
                        );
                    }
                }
            }
            hir::ExprKind::MethodCall(seg, ..) if seg.ident.as_str() == "expose_bytes" => {
                self.payload_read(tcx, expr.span, "expose_bytes");
            }
            _ => {}
        }
    }

    /// `ZK-030`, `ZK-031`: a log line of the relay or the SFU formats no
    /// identifier above `debug`, and no address at any level.
    /// The type of each value is read through its fields, so a name, an
    /// alias or a wrapper hides neither.
    pub(super) fn naming_expr<'tcx>(
        &mut self,
        cx: &LateContext<'tcx>,
        expr: &'tcx hir::Expr<'tcx>,
    ) {
        let tcx = cx.tcx;
        let typeck = cx.typeck_results();
        let Some(level) = log_level(expr.span) else {
            return;
        };
        let hir::ExprKind::Call(func, args) = expr.kind else {
            return;
        };
        let Some(callee) = path_callee(typeck, func) else {
            return;
        };
        let reach = reached(tcx, callee);
        let formats = (reach.krate == "core"
            && reach.owner.as_deref() == Some("Argument")
            && reach.name.starts_with("new"))
            || (reach.krate.starts_with("tracing")
                && ["debug", "display"].contains(&reach.name.as_str()));
        if !formats {
            return;
        }
        for arg in args {
            let ty = typeck.expr_ty(arg);
            if holds(tcx, ty, &|t| address(tcx, t)) {
                self.wired(
                    tcx,
                    arg.span,
                    "ZK-031",
                    &format!("a log line names a network address: `{ty}`"),
                );
            } else if level == Level::Loud && holds(tcx, ty, &|t| identifier(tcx, t)) {
                self.wired(
                    tcx,
                    arg.span,
                    "ZK-030",
                    &format!("a log line at the info level or above names an identifier: `{ty}`"),
                );
            }
        }
    }

    /// Records a read of a payload's bytes in the file of `span`
    /// (`SRV-001`).
    fn payload_read(&mut self, tcx: TyCtxt<'_>, span: Span, what: &str) {
        let file = self.files_of(tcx, span).concat();
        let at = place::position(tcx, &self.unit, span).at();
        let entry = self.relay_files.entry(file).or_default();
        if entry.reads.is_none() {
            entry.reads = Some((at, what.to_owned()));
        }
    }

    /// `SRV-001`: a function of the relay that takes a ciphertext whole, bare
    /// or as the role of `Payload<Ciphertext>`, reads its bytes.
    pub fn relay_params(&mut self, tcx: TyCtxt<'_>, def: LocalDefId) {
        if self.test || self.unit.krate != "ambre-server" {
            return;
        }
        let sig = tcx
            .fn_sig(def)
            .instantiate_identity()
            .skip_normalization()
            .skip_binder();
        for input in sig.inputs() {
            let ty::Ref(_, inner, _) = input.kind() else {
                continue;
            };
            let Some((name, _)) = head(tcx, *inner) else {
                continue;
            };
            let role = match inner.kind() {
                ty::Adt(_, args) => args.types().next().and_then(|a| head(tcx, a)),
                _ => None,
            };
            let whole = name == "Ciphertext"
                || (name == "Payload" && role.is_some_and(|(r, _)| r == "Ciphertext"));
            if whole {
                self.payload_read(tcx, tcx.def_span(def), "a ciphertext taken whole");
            }
        }
    }

    /// Once the unit is read: refuses each file of the relay that reads a
    /// payload's bytes and holds a log line (`SRV-001`).
    pub fn relay_logs(&mut self) {
        let files = std::mem::take(&mut self.relay_files);
        for file in files.into_values() {
            if let (Some((at, what)), true) = (file.reads, file.logs) {
                self.refuse(
                    "boundary",
                    format!("{at}: a file that logs reads a payload's bytes: `{what}` (SRV-001)"),
                );
            }
        }
    }
}
