use super::*;
use ambre_core::{Ms, TimeSpan};
use std::cell::Cell;
use std::collections::VecDeque;

/// Answers each request with the next scripted answer. A request past the
/// script fails at once, or never answers once `silent` is set.
#[derive(Default)]
pub(crate) struct Scripted {
    answers: RefCell<VecDeque<Result<Incoming, String>>>,
    /// Every request handed over, in order.
    pub sent: RefCell<Vec<Outgoing>>,
    /// Whether a request past the script hangs instead of failing.
    pub silent: Cell<bool>,
    /// Every deadline a silent transport waited out, in milliseconds.
    pub waited: RefCell<Vec<TimeSpan<Ms>>>,
}

impl Scripted {
    /// A transport answering with `answers`, as a status and a JSON body,
    /// or as no answer at all.
    pub(crate) fn new(
        answers: impl IntoIterator<Item = Result<(u16, serde_json::Value), String>>,
    ) -> Self {
        let answers = answers
            .into_iter()
            .map(|answer| {
                answer.map(|(status, body)| Incoming {
                    status: HttpStatus::new(status),
                    body: Payload::<HttpBody>::new(serde_json::to_vec(&body).unwrap()),
                })
            })
            .collect();
        Self {
            answers: RefCell::new(answers),
            ..Self::default()
        }
    }

    /// Hands over `answer` after the scripted ones, a success as it is.
    pub(crate) fn then_bytes(self, answer: Vec<u8>) -> Self {
        self.answers.borrow_mut().push_back(Ok(Incoming {
            status: HttpStatus::new(200),
            body: Payload::<HttpBody>::new(answer),
        }));
        self
    }

    /// Hands over `answers` after the scripted ones.
    pub(crate) fn then(
        self,
        answers: impl IntoIterator<Item = Result<(u16, serde_json::Value), String>>,
    ) -> Self {
        let next = Self::new(answers);
        self.answers
            .borrow_mut()
            .append(&mut next.answers.borrow_mut());
        self
    }

    /// A transport answering once, a success whose body is `body` as written.
    pub(crate) fn body(body: &str) -> Self {
        let answer = Incoming {
            status: HttpStatus::new(200),
            body: Payload::<HttpBody>::new(body.as_bytes().to_vec()),
        };
        Self {
            answers: RefCell::new([Ok(answer)].into()),
            ..Self::default()
        }
    }

    /// The method and the URL of each request handed over.
    pub(crate) fn calls(&self) -> Vec<(Method, String)> {
        self.sent
            .borrow()
            .iter()
            .map(|r| (r.method, r.url.reveal().to_owned()))
            .collect()
    }
}

impl Transport for Scripted {
    async fn send(&self, request: &Outgoing) -> Result<Incoming, TransportError> {
        self.sent.borrow_mut().push(request.clone());
        let answer = self.answers.borrow_mut().pop_front();
        match answer {
            Some(answer) => answer.map_err(TransportError::Fetch),
            None if self.silent.get() => std::future::pending().await,
            None => Err(TransportError::Fetch("no answer scripted".to_owned())),
        }
    }

    /// A silent transport's clock jumps straight to the deadline. Any
    /// other never reaches it, so a scripted answer always wins.
    async fn elapse(&self, span: TimeSpan<Ms>) {
        if !self.silent.get() {
            return std::future::pending().await;
        }
        self.waited.borrow_mut().push(span);
    }
}

/// A session holding the access token `access` and the refresh token
/// `refresh`, against `https://relay.test`.
pub(crate) fn session(access: &str, refresh: &str) -> AuthContext {
    AuthContext {
        api_base: crate::http::Url::<crate::http::RelayHost>::new("relay.test".to_owned()),
        url_scheme: UrlScheme::Https,
        tokens: Rc::new(RefCell::new(Some(TokenPair::new(
            Credential::new(access.to_owned()),
            Credential::new(refresh.to_owned()),
            TimeSpan::<ambre_core::Sec>::new(900),
        )))),
        renewing: Rc::new(futures_util::lock::Mutex::new(())),
        renewed: None,
        kept: None,
    }
}

/// A fresh token pair as the relay's refresh route answers it.
pub(crate) fn renewed(access: &str) -> serde_json::Value {
    serde_json::json!({
        "access_token": access,
        "refresh_token": "refresh-2",
        "access_expires_in": 900,
    })
}

/// Stands a relay behind the `fetch` of the browser: it answers each request
/// with `status` and `body`. Only a test of the wasm tier runs it, for code
/// that reaches the relay through `Fetch` alone.
#[cfg(target_arch = "wasm32")]
pub(crate) fn answer_fetch(status: u16, body: &serde_json::Value) {
    js_sys::Function::new_with_args(
        "status, body",
        "globalThis.asked = [];
         globalThis.fetch = async (request) => {
             globalThis.asked.push(request.method + ' ' + request.url);
             return new Response(body, { status });
         };",
    )
    .call2(
        &wasm_bindgen::JsValue::NULL,
        &status.into(),
        &body.to_string().into(),
    )
    .expect("the relay stands");
}

/// The method and the URL of each request [`answer_fetch`] answered.
#[cfg(target_arch = "wasm32")]
pub(crate) fn fetched() -> Vec<String> {
    let asked = js_sys::Reflect::get(&js_sys::global(), &"asked".into()).expect("a list");
    js_sys::Array::from(&asked)
        .iter()
        .filter_map(|line| line.as_string())
        .collect()
}
