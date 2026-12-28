# AMBRE — PROGRAMMATIC API

**Type:** Horizontal (framework)

> The stable programmatic surface of Ambre: how a person, a CLI or a machine process opens
> resources, reads and changes content, collaborates, and observes results without depending on
> the browser UI or on the private message bus.

This document owns the public client API and its adapters. Machine identity and key custody are
owned by `ambre-spec-machine-access.md`; the client/server trust boundary by
`ambre-spec-zero-knowledge.md`; the internal thread protocol by
`ambre-spec-message-bus.md`; the runtime split by `ambre-spec-architecture.md`.

**Status:** proposal. This document records architectural constraints and a target shape. It does
not claim that a native client, public API, CLI or MCP server exists.

---

## 1. CONTRACT

The prefix is `PAPI`. Requirements below are proposed and remain unimplemented until a mechanism
and a test are recorded.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PAPI-001` | `INV` | The public programmatic API MUST be a stable métier interface, independent of the UI message bus. | this spec section 2 | not built | API facade and compatibility policy | proposed |
| `PAPI-002` | `INV` | `LogicCommand`, `AppCommand`, `UiEvent` and `LogicEvent` MUST NOT be exposed as public API contracts. | `ambre-logic/src/app.rs`; `ambre-bus/src/logic.rs` | not built | none | proposed |
| `PAPI-003` | `INV` | Every programmatic document operation MUST pass through the same document engine and collaboration/session invariants as the interactive client. | `ambre-logic/src/dispatch.rs`; `live_doc.rs` | not built | extract host-independent session runtime | proposed |
| `PAPI-004` | `INV` | A programmatic client MUST NOT treat `DocState` alone as an opened collaborative document. | `doc_state.rs`; `live_doc.rs` | not built | session host abstraction | proposed |
| `PAPI-005` | `INV` | A client host MUST preserve the separation between document logic, cryptographic/network work, and host-specific I/O. | `ambre-spec-architecture.md` (`ARCH-004`, `ARCH-005`) | not built | resolve native execution model | proposed |
| `PAPI-006` | `INV` | The relay MUST never receive plaintext document content or document keys through the programmatic API. | `ambre-spec-zero-knowledge.md`; `ambre-spec-machine-access.md` | not built | tests across every adapter | proposed |
| `PAPI-007` | `INV` | CLI, MCP, language bindings and future SDKs MUST be adapters over one client capability model, not independent implementations of document semantics or cryptography. | this spec section 4 | not built | adapter crates and conformance tests | proposed |
| `PAPI-008` | `INV` | Every machine process MUST act under an explicit machine identity and scoped access grant; it MUST NOT inherit a user's ambient authority implicitly. | `ambre-spec-machine-access.md` | not built | identity lifecycle and authorization model | proposed |
| `PAPI-009` | `INV` | A read or write MUST be authorized against the current document role and machine grant; local checks MUST NOT replace relay-side validation. | `ambre-logic/src/dispatch.rs`; `ambre-spec-membership.md` | not built | unify local and relay authorization errors | proposed |
| `PAPI-010` | `INV` | The API MUST distinguish durable document changes from view-only, presence and ephemeral operations. | `ambre-logic/src/app.rs`; app command classifiers | not built | métier operation taxonomy | proposed |
| `PAPI-011` | `INV` | The API MUST expose asynchronous completion and failure for operations whose result depends on relay, storage, replay or conversion work. | `ambre-logic/src/dispatch.rs`; `entry.rs` | not built | public async result/event model | proposed |
| `PAPI-012` | `INV` | Public errors MUST be typed, stable and free of plaintext document content, keys, credentials and secret-bearing debug output. | zero-knowledge posture; app debug redaction | not built | error taxonomy and redaction tests | proposed |
| `PAPI-013` | `INV` | A client MUST expose explicit lifecycle operations for opening, readiness, closing and reconnecting a collaborative resource. | `LiveDoc`; `entry.rs` | not built | session API | proposed |
| `PAPI-014` | `INV` | The API MUST support cancellation and bounded resource use for long-running reads, imports, exports and streams. | current sliced replay/import/export paths | not built | cancellation and budgets | proposed |
| `PAPI-015` | `INV` | Public API compatibility MUST be versioned independently from internal Rust enums and relay wire types. | `ambre-spec-architecture.md` (`ARCH-006`); machine-access section 6 | not built | versioning policy | proposed |
| `PAPI-016` | `INV` | No adapter may expose a generic escape hatch that injects arbitrary internal commands, deltas or plaintext network payloads. | this spec sections 2 and 4 | not built | API surface audit | proposed |
| `PAPI-017` | `INV` | Content-dependent automation MUST execute on an endpoint holding the necessary document keys; the relay MUST NOT inspect content to trigger it. | `ambre-spec-machine-access.md` section 3 | not built | event delivery and runner model | proposed |
| `PAPI-018` | `INV` | Sending plaintext to a hosted model or third-party tool MUST be an explicit, separately governed disclosure, not an implicit property of local API access. | `ambre-spec-machine-access.md` section 3 | not built | tool consent and data-flow UX | proposed |

---

## 2. WHAT THE CODE ALREADY TELLS US

The current implementation has useful seams, but none is itself the public API.

### 2.1 `LogicCommand`: internal runtime protocol

`ambre_bus::LogicCommand<AppCommand, Murmure>` is the typed UI-to-Logic bus. It carries several
planes:

- document content commands;
- channel and space operations;
- service requests;
- lifecycle/control operations;
- browser/runtime work such as local restore, fonts, locale, settings and state resends.

It is deliberately an internal closed protocol. It contains transport and UI lifecycle concepts,
and its shape can change with the thread architecture. Publishing it would freeze the wrong
abstraction and leak implementation details into every SDK.

### 2.2 `AppCommand`: engine-facing, but not a métier API

`AppCommand` is a closed sum of `TrameCommand`, `ToileCommand` and `ProseCommand`. It is closer
to document semantics, but it is still the UI-to-engine vocabulary.

The command families include presentation and viewport concerns alongside edits. Examples include
page/flow/layout requests in Prose, slide navigation and presentation mode in Toile, and selection
or viewport requests in Trame. Exposing these enums would make a CLI or agent speak in gestures
designed for a view.

The API should instead offer stable operations meaningful to a caller: read a range, update cells,
insert rows, add a comment, edit a block, create a shape, export a document, and so on. The exact
operation catalogue belongs to each application's public API section and must be derived from
actual engine capabilities.

### 2.3 `DocState`: model state, not a live session

`DocState` is a closed sum over Trame, Toile and Prose. It owns application state and exposes
useful model-level operations such as snapshot import, remote delta application, schema version and
export. It contains no transport handles.

It is therefore a good engine boundary, but not a sufficient object for a connected client.
Creating a `DocState` and applying local edits does not establish a valid collaborative session.

### 2.4 `LiveDoc`: the invariants that must survive extraction

The current `LiveDoc` wraps `DocState` with session state, including:

- the caller's document role;
- the PeerID under which local edits are authored;
- edits and restores held until that identity exists;
- relay replay readiness and the version vector;
- sequence ledger and deltas waiting for dependencies;
- pending replay slices;
- local persistence accounting;
- the send window and collaborators/presence state.

These are not optional implementation decorations. They prevent edits from being authored under
an identity that cannot be sent, preserve replay ordering, and coordinate local durability with
relay delivery. A native client must preserve these semantics.

The API should not expose `LiveDoc` fields or make callers responsible for manipulating them.
They belong behind a session handle.

### 2.5 Dispatch is an effect interpreter

The current inbound path does more than forward commands:

1. checks local storage pressure and refuses writes when unsent edits cannot be safely persisted;
2. settles in-flight exports where required;
3. applies local role gates;
4. waits for the session identity before taking a mutation;
5. handles conversions and special exports;
6. calls the relevant application engine;
7. interprets the outcome into UI events, CRDT deltas, ephemeral messages, service requests and
   persistence writes.

The outbound path saves and sends the same delta, routes ephemeral payloads, and lowers service
requests. The inbound Sync path applies snapshots/deltas, checks signatures and authorship,
adopts session identity, handles replay/readiness and routes service responses.

The extraction seam is therefore not simply `handle_app_command`. The responsibilities need to be
separated into:
- a host-independent session coordinator and effect model;
- application engine calls;
- host adapters for network, crypto, local durable storage, clocks and conversion facilities;
- presentation adapters for UI events.

Do not rewrite the dispatcher wholesale. Extract one responsibility at a time and keep the current
WASM runtime as the first conformance host.

---

## 3. TARGET ARCHITECTURE

### 3.1 One client runtime, multiple hosts

The public API is a façade over a client runtime. The runtime owns the open sessions and coordinates
application engines, synchronization and local durability.

| Layer | Responsibility | Public? |
|---|---|---|
| Application engines | Trame, Toile, Prose document semantics and calculations | No; exposed through métier operations |
| Session coordinator | Open state, identity, replay, role, pending edits, causal ordering, send windows | No; behind handles |
| Client façade | Stable typed operations, resource handles, results and subscriptions | Yes |
| Host adapters | Browser/desktop/native transport, crypto execution, durable storage, clocks, files | Implemented per host |
| CLI / MCP / SDKs | Translate external calls to the façade | Yes, as adapters |

The interactive WASM application and native programmatic clients should host the same semantic client
runtime. They need not use the same low-level host adapters.

### 3.2 Important architecture conflict to resolve

The current architecture contract says cryptographic operations run in the Sync worker
(`ARCH-004`), and network calls leave through that worker (`ARCH-005`). The Machine Access spec
describes a Rust client library that seals envelopes and can run natively.

Those statements are not yet a complete host design. A native process has no browser Sync worker.
Before implementation, choose and specify one of these equivalent *execution-boundary* approaches:

1. **Host-owned Sync executor:** the native host runs a dedicated sync/crypto execution context
   with the same authority boundary as the browser Sync worker.
2. **Portable Sync runtime:** extract the Sync state machine into host-independent Rust code, while
   each host supplies a dedicated executor and I/O adapters. Browser and native hosts keep the
   cryptographic boundary explicit.
3. **Revised architecture rule:** explicitly permit crypto in a native client runtime under a
   separately enforced boundary, while retaining the browser worker restriction.

Do not quietly let `ambre-logic` depend on `ambre-crypto` or transport crates to make native
support convenient. That would violate the current crate boundary and risk placing keys in the
wrong execution context.

The exact choice is open. It must be resolved before claiming that one native `ambre-client`
crate can simply host all existing browser behavior.

### 3.3 Session handle, not raw state

The API should return a handle representing a live, authorized session, not a bare `DocState`.
Conceptually:

```rust
pub struct Client { /* runtime and host-owned services */ }
pub struct DocumentSession { /* opaque handle to one LiveDoc-like session */ }

impl Client {
    pub async fn open_document(
        &self,
        id: DocumentId,
    ) -> Result<DocumentSession, OpenError>;
}

impl DocumentSession {
    pub async fn ready(&self) -> Result<DocumentInfo, SessionError>;
    pub async fn close(self) -> Result<(), CloseError>;
    pub fn subscribe(&self) -> DocumentEvents;
}
```

This is illustrative, not a frozen Rust signature. In particular:
- opening and readiness may be distinct because identity assignment and relay replay are asynchronous;
- the handle must not expose internal PeerIDs, sequence ledgers, raw CRDT deltas or send windows;
- close must define what happens to pending writes and local persistence;
- dropping a handle must not silently discard unsent durable changes;
- multiple handles for one document need a defined ownership and fan-out policy.

A session handle is a capability: it grants only the operations allowed by the identity and role
under which it was opened.

### 3.4 Operations and results

The public vocabulary should be organized around resource and intent, not UI gestures.

Initial resource families:

| Resource | Candidate operations | Notes |
|---|---|---|
| Account | authenticate, list accessible resources, inspect identity, revoke machine | Credentials and machine lifecycle are separately specified |
| Document | create, open, duplicate, import, export, close | Creation and import must preserve current lifecycle guarantees |
| Trame workbook | read range, write cells, insert/delete rows or columns, format, search, replace | Do not expose viewport/selection as default API |
| Toile board | read objects, add/update/remove objects, group, reorder, export | Do not expose slide-player navigation as document editing |
| Prose document | read blocks, insert/update/delete blocks, apply formatting, search, export | Layout and pagination are view concerns unless a caller explicitly requests rendered output |
| Murmure | list/open channels, read/send messages, manage membership where authorized | Murmure is not a `DocState` variant; its channel/space runtime has distinct semantics |
| Collaboration | observe members/presence, subscribe to document changes | Presence is ephemeral and should not be confused with durable content |
| Files/media | upload, retrieve, import, export | File bytes and conversion may require asynchronous host services |

This table is a resource map, not a commitment that every operation is in the first release.
Each application's API contract must list supported operations, payloads, limits and failure
conditions. Do not mechanically mirror every `AppCommand` variant.

A write should report at least the distinction between:
- **accepted locally:** the engine applied the operation and produced a local change;
- **durable locally:** the change is safely held by the local store, where the host has one;
- **acknowledged remotely:** the relay accepted the corresponding update;
- **rejected:** the engine, local policy, role gate or relay refused it.

These are different milestones. A single boolean named `success` would be misleading. The public
contract must decide whether methods await one milestone or return an operation receipt that can be
observed until later milestones.

### 3.5 Events and subscriptions

Events should be typed and stable, with explicit scope:

- document content changed (with a documented payload strategy);
- document became ready / replay completed;
- local write persisted;
- remote acknowledgement or rejection;
- role or membership changed;
- collaborator/presence changed;
- connection state changed;
- operation failed or was cancelled.

Do not promise a full document snapshot on every event. That would be expensive for large
workbooks and documents. Do not expose raw Loro updates as the default event API either: that
couples consumers to the CRDT representation and creates a bypass around validation and
authorization. If a low-level replication API is ever required, specify it as a separate,
explicitly unstable or separately versioned interface.

Subscribers need bounded buffering and a defined slow-consumer policy. A stalled MCP client or
language binding must not cause unbounded memory growth in the core runtime.

---

## 4. ADAPTERS

### 4.1 Rust API first

Rust is the reference implementation because the engines, session runtime and current client are
Rust. It should define the canonical semantics and typed errors.

Avoid making the public API a direct re-export of internal crate types. Internal enums evolve with
the UI and implementation. Public DTOs and operation types should be deliberately curated.

A Rust API does not require every consumer to write Rust. It gives the other adapters one semantic
reference to follow.

### 4.2 CLI

The CLI should be a thin process-level adapter over the same client façade.

It should:
- support interactive login/unlock and non-interactive machine credentials;
- use OS-appropriate secure credential storage where available;
- offer explicit document and resource selection;
- provide machine-readable output (JSON) as well as human-readable output;
- write exported files only to caller-selected destinations;
- send diagnostics to stderr and reserve stdout for requested data;
- return stable exit codes and avoid printing secrets or document contents in error logs.

The CLI is not a second API and must not implement its own CRDT or crypto behavior.

### 4.3 MCP

MCP is an adapter for agent tool discovery and invocation, not the domain API itself.

It should:
- expose only tools allowed by the machine identity's grants;
- declare input schemas, output schemas and limits;
- use narrow tools rather than a generic `execute_command` or arbitrary internal command bridge;
- keep read and write capabilities distinguishable;
- require explicit confirmation for high-impact actions where the product policy requires it;
- return bounded results and support pagination or continuation for large data;
- report partial completion and asynchronous operation status honestly.

MCP tool names and schemas may evolve under their own compatibility policy, but their semantics
must map to the canonical client operations.

### 4.4 Language bindings

Python and TypeScript bindings may be added when concrete demand justifies them. They should call
the same Rust implementation (through an appropriate binding/runtime boundary) and must not
reimplement cryptography, CRDT logic or authorization.

Do not commit to a binding technology until the native runtime and distribution/licensing model
are settled. The current workspace licence and the client-library licensing question in
`ambre-spec-machine-access.md` remain relevant.

---

## 5. SECURITY AND TRUST

### 5.1 Principals and capabilities

A programmatic caller is not automatically the signed-in human. The API must distinguish:
- a human session acting interactively;
- a local process explicitly delegated a subset of the human's capabilities;
- an autonomous machine with its own identity and grant.

Machine identity, host declaration, access class, key wrapping and revocation are owned by
`ambre-spec-machine-access.md`. This spec owns how those grants become API capabilities.

Capabilities should be scoped at least by:
- resource (account, document, channel, space);
- operation (read, write, export, manage members, post to inbox);
- lifetime / expiry;
- host or machine identity;
- optional limits (rate, bytes, result size).

A generic bearer token that implicitly grants all user access is not an acceptable substitute.

### 5.2 Key custody

The API must not invent a privileged server-side plaintext mode. A process that reads content is an
endpoint with access to the relevant key material. The user must be able to see and revoke that
machine's access.

Revocation cannot erase plaintext already read or copied. Key rotation prevents access to content
sealed under the new key, not retroactively to prior plaintext.

### 5.3 External tools and models

An agent may use a local model or call a hosted model. These are separate trust decisions.
Before plaintext is sent to an external model or tool, the integration must make the disclosure
boundary explicit and apply the configured policy. Running the agent locally does not make a
remote model call local or E2EE.

### 5.4 Audit and redaction

Audit records should identify the machine, principal, resource, operation, time, result and
correlation ID. They should not contain document plaintext, keys, access tokens or sensitive
operation payloads by default.

Debug formatting of public and internal types must preserve the existing redaction posture. A
failed operation must not dump a command payload that contains user text or credentials.

---

## 6. ERROR MODEL AND OPERATIONAL BEHAVIOUR

The final taxonomy is open, but errors must distinguish at least:

| Category | Examples |
|---|---|
| Authentication | missing, expired, revoked or invalid credentials |
| Authorization | role insufficient, grant missing, machine removed |
| Session | opening, identity pending, replay pending, closed, reconnecting |
| Conflict / validation | invalid input, schema mismatch, unsupported operation |
| Local durability | store full, quota exceeded, persistence unavailable |
| Remote service | relay unavailable, rate limited, request refused |
| Crypto / integrity | key unavailable, signature invalid, envelope cannot be opened |
| Resource limits | payload too large, result truncated, operation budget exceeded |
| Cancellation | caller cancelled, deadline elapsed, host shut down |

Errors should carry a stable code, safe message, retryability classification and correlation ID.
Internal diagnostics may carry more detail but must remain redacted.

The API must define:
- timeouts and cancellation semantics;
- reconnect and retry policy;
- idempotency guarantees for retried writes;
- what happens when the process crashes after local application but before relay acknowledgement;
- how callers resume or reconcile pending operations;
- per-operation and per-subscription resource limits.

Never blindly retry a non-idempotent write because a network timeout made its result ambiguous.

---

## 7. IMPLEMENTATION STRATEGY

Extract incrementally. The current WASM application remains the reference host throughout.

1. **Inventory current behavior.** Classify each app command as durable mutation, read/query, view-only,
   ephemeral/presence, service request, import/export or lifecycle. Record role checks, async work,
   local persistence and relay dependencies.
2. **Make outcomes explicit.** Keep engine results typed, but introduce a host-independent effect
   representation for display-independent results, CRDT updates, ephemeral effects, service work
   and persistence work. Do not prematurely generalize every application into one trait.
3. **Extract the session coordinator.** Move only the responsibilities that are genuinely
   host-independent: identity gating, replay/readiness, causal checks, role policy, pending writes
   and send-window semantics. Preserve behavior with the current Logic dispatcher as a test oracle.
4. **Define host ports.** Specify the interfaces for sync/crypto execution, durable local storage,
   clock/deadline, conversion and file I/O. Keep browser APIs out of the coordinator.
5. **Build a native host.** Implement the same session semantics with a native executor and native
   durable storage. Prove open/replay/edit/persist/send/reconnect before adding a broad API.
6. **Add the métier façade.** Start with a small useful vertical slice (open document, readiness,
   read, write, observe, close) and one app's concrete operations. Do not publish every engine
   command at once.
7. **Add CLI, then MCP.** Both consume the same façade. Add bindings only when their distribution
   and support costs are understood.

The extraction must not duplicate business logic. If the same operation has one path in the UI and
a separate path in the CLI, the architecture has failed this objective.

---

## 8. TESTING AND ACCEPTANCE

The native client is not complete because it compiles. It must demonstrate the same invariants as
the browser client.

Required test families:

- **Host parity:** run shared session and operation tests against browser and native adapters.
- **Identity gate:** a write issued before session identity is held and applied only under the
  assigned identity, or rejected according to the same bounded policy.
- **Replay gate:** writes and reads observe the documented readiness guarantees while replay is
  pending.
- **Role gate:** read-only sessions cannot mutate locally; relay rejection remains authoritative.
- **Persistence pressure:** a full or failed local store cannot silently lose an accepted edit.
- **Causal ordering:** missing dependencies, duplicate delivery and reconnect do not corrupt state.
- **Retry safety:** ambiguous network outcomes do not duplicate non-idempotent effects.
- **Slow consumers:** event subscribers cannot cause unbounded buffering.
- **Security:** no plaintext or key reaches relay-facing requests; no secret appears in logs or
  errors; adapters cannot inject raw deltas or bypass authorization.
- **MCP isolation:** one machine's tools cannot address resources outside its grant.
- **Crash recovery:** restart between local application, persistence and relay acknowledgement
  recovers or reports the operation without silent loss.

The current Logic dispatch tests should remain and be extended rather than replaced by tests of a
new façade alone.

---

## 9. OPEN DECISIONS

These are intentionally not guessed in this document.

1. **Crypto execution boundary on native:** dedicated native Sync executor, portable Sync runtime,
   or an explicit revision of `ARCH-004`.
2. **Client crate graph:** whether `ambre-client` is a façade crate over extracted runtime crates,
   or whether the existing `ambre-logic` crate becomes host-neutral behind features. Do not choose
   based on crate naming; choose based on dependency and capability boundaries.
3. **Runtime concurrency model:** actor/mailbox, explicit mutable session driver, or another model.
   Preserve single ownership of session state; do not introduce shared mutable document state merely
   to make handles convenient.
4. **Async API shape:** async methods plus event streams, operation receipts, or a combination.
5. **Public identifiers and DTOs:** stable public IDs, pagination cursors, value types and schema
   evolution.
6. **Authentication:** interactive unlock, local delegation, autonomous machine credentials,
   expiry and revocation flow.
7. **Idempotency:** operation IDs and retry semantics for each write family.
8. **Distribution and licence:** Rust crate publication, CLI packaging, MCP packaging, bindings and
   client licence.
9. **V1 scope:** first app and minimum operation set. Do not let a broad API project delay the
   product's core document workflows.

---

## 10. OWNERSHIP

| Question | Owner |
|---|---|
| What the relay can learn, and where plaintext may exist | `ambre-spec-zero-knowledge.md` |
| Machine classes, key grants, machine identity and revocation | `ambre-spec-machine-access.md` |
| Membership roles and document key wrapping | `ambre-spec-membership.md` |
| Key rotation | `ambre-spec-key-rotation.md` |
| Internal thread messages and their serialization | `ambre-spec-message-bus.md` |
| Thread/worker and crate boundaries | `ambre-spec-architecture.md` |
| Public métier operations per app | this spec and each app's API section |
| CLI commands and exit codes | future CLI feature spec |
| MCP tools and schemas | future MCP feature spec |
| Relay HTTP/WebSocket wire protocol | `ambre-protocol` and server specs |

* **Implementation status:** this is a proposed contract. The current browser Logic runtime exists;
  a portable native session runtime and public programmatic API do not yet exist.
