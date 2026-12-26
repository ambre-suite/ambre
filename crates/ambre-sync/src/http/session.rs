//! A request under the session reads its tokens from one store. A renewal
//! of the pair passes one gate, so two never run at once (`SYNC-184`).

use super::*;

#[derive(Clone)]
pub(crate) struct AuthContext {
    pub api_base: crate::http::Url<crate::http::RelayHost>,
    pub url_scheme: crate::http::UrlScheme,
    pub tokens: TokenStore,
    /// The gate every renewal of `tokens` passes, so two never run at once
    /// (`SYNC-184`). Each context over one store shares it.
    pub renewing: Rc<futures_util::lock::Mutex<()>>,
    /// Where a renewal reports that it replaced the pair, so the worker arms
    /// the next renewal ahead of the expiry. `None` for a context whose
    /// store is not the worker's yet.
    pub renewed: Option<ambre_bus::conduit::UnboundedSender<crate::SyncEvent>>,
    /// The record the device keeps of this session, which every tab of the
    /// origin shares. `None` for a session the device does not keep. A
    /// renewal of a kept session runs under the lock of that record and
    /// sends the refresh token it holds (`SRV-330`).
    pub kept: Option<crate::kept::KeptLink>,
}

/// Renews `refresh_token` into a pair, through `transport` to the relay at
/// `api`. The relay honours the token once (`SRV-009`), so the caller orders
/// the renewals of one token. A session orders them through its gate, and
/// the tabs through the lock of the kept record (`SRV-330`).
pub(crate) async fn redeem_via(
    transport: &impl Transport,
    api: &Url<ApiRoot>,
    refresh_token: &Credential<RefreshToken>,
) -> Result<TokenPair, HttpError> {
    let url = api.route("/auth/refresh");
    let body = RefreshRequest {
        refresh_token: refresh_token.clone(),
    };
    post_json_via::<_, TokenPair>(transport, &url, &body).await
}

impl AuthContext {
    /// The root of the relay routes this session talks to.
    pub(crate) fn api_root(&self) -> Url<ApiRoot> {
        Url::<ApiRoot>::of(self.url_scheme, &self.api_base)
    }

    pub(super) fn access_token(&self) -> Result<Credential<AccessToken>, HttpError> {
        self.tokens
            .borrow()
            .as_ref()
            .map(|t| t.access_token().clone())
            .ok_or(HttpError::Local(LocalFailure::NotSignedIn))
    }

    fn refresh_token(&self) -> Result<Credential<RefreshToken>, HttpError> {
        self.tokens
            .borrow()
            .as_ref()
            .map(|t| t.refresh_token().clone())
            .ok_or(HttpError::Local(LocalFailure::NotSignedIn))
    }

    /// Whether the store still holds the pair of `access`.
    pub(super) fn holds(&self, access: &Credential<AccessToken>) -> bool {
        self.tokens
            .borrow()
            .as_ref()
            .is_some_and(|t| t.access_token().matches(access))
    }

    /// Renews the pair that holds `stale` over the browser's `fetch`. The
    /// socket calls it on its own refusal, and the worker ahead of the
    /// expiry. Only the wasm build reaches either.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        expect(
            dead_code,
            reason = "only the wasm socket and timer renew the token pair over fetch"
        )
    )]
    pub(crate) async fn renew(&self, stale: &Credential<AccessToken>) -> Result<(), HttpError> {
        self.renew_via(&Fetch, stale).await
    }

    /// Renews the pair that holds `stale` through `transport`. The refresh
    /// token is the one credential the request carries. Each access token
    /// is renewed once (`SYNC-184`):
    /// * the gate makes a second caller wait for the renewal in flight;
    /// * a caller whose token is no longer stored sends nothing, since the
    ///   renewal it waited for already replaced it.
    ///
    /// The relay honours each refresh token once (`SRV-009`), so a second
    /// renewal of one pair would be refused and fail its caller. An answer
    /// that lands after a sign-out is dropped, so the sign-out leaves no
    /// token (`SYNC-100`).
    pub(crate) async fn renew_via(
        &self,
        transport: &impl Transport,
        stale: &Credential<AccessToken>,
    ) -> Result<(), HttpError> {
        let _turn = self.renewing.lock().await;
        if !self.holds(stale) {
            return Ok(());
        }
        let held = self.refresh_token()?;
        let next = match &self.kept {
            Some(link) => link.rotate_via(transport, &self.api_root(), held).await,
            None => redeem_via(transport, &self.api_root(), &held).await,
        };
        if !self.holds(stale) {
            return Ok(());
        }
        let next = next.inspect_err(|e| {
            let ended = match e.code() {
                Some(RefusalCode::SessionEnded) => crate::SyncEvent::SessionEnded,
                Some(RefusalCode::AccountDeleted) => crate::SyncEvent::AccountDeleted,
                _ => return,
            };
            if let Some(renewed) = &self.renewed {
                let _ = renewed.send(ended);
            }
        })?;
        *self.tokens.borrow_mut() = Some(next);
        if let Some(renewed) = &self.renewed {
            let _ = renewed.send(crate::SyncEvent::TokensRenewed);
        }
        Ok(())
    }

    /// Renews the pair the store holds now, through `transport`. A key store
    /// that finds the keys stored already renews its keyless pair, and the
    /// relay mints the next one under the registered key (`SRV-320`).
    pub(crate) async fn renew_held_via(&self, transport: &impl Transport) -> Result<(), HttpError> {
        let stale = self.access_token()?;
        self.renew_via(transport, &stale).await
    }

    /// Revokes the session's refresh token at the relay over the browser's
    /// `fetch` (`SRV-026`).
    pub(crate) async fn revoke(&self) -> Result<(), HttpError> {
        self.revoke_via(&Fetch).await
    }

    /// Revokes the session's refresh token through `transport`. The route
    /// takes the access token, so a refused one is renewed first. The body
    /// is built again after that renewal: the renewal replaced the refresh
    /// token, and revoking the old one would leave the new one alive.
    pub(super) async fn revoke_via(&self, transport: &impl Transport) -> Result<(), HttpError> {
        let url = self.api_root().route("/auth/logout");
        let send = || async {
            // The same body as a renewal's: the refresh token alone.
            let body = RefreshRequest {
                refresh_token: self.refresh_token()?,
            };
            let mut request = Outgoing::json(Method::Post, (&url).into(), &body)?;
            let access = self.access_token()?;
            request.bearer = Some(access.clone());
            let resp = exchange(transport, &request).await?;
            Ok::<_, HttpError>((request, resp, access))
        };
        let (mut request, mut resp, sent) = send().await?;
        if resp.status == HttpStatus::new(401) {
            self.renew_via(transport, &sent).await?;
            (request, resp, _) = send().await?;
        }
        expect_ok(&request, &resp)
    }
}
