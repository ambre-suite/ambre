# AMBRE -- FEATURE: THE PROGRAMMATIC CLIENT

**Type:** Horizontal (framework)
**Applications:** Prose, Trame, Toile, Murmure

> A person or a program uses Ambre through one client interface. The same resource rules hold
> whether the caller is the application, a command line or an agent.

* The relay remains blind: a program that reads content is a client holding the necessary keys,
  not a server-side API consumer. This document owns the public client contract and its surfaces.
  Machine classes and key grants belong to `ambre-spec-machine-access.md`; the trust boundary
  belongs to `ambre-spec-zero-knowledge.md`.

---

## 1. CONTRACT

The prefix is `PAPI`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PAPI-001` | `INV` | The public client API MUST express operations in stable product terms, independently of the private UI message bus. | derived; this spec section 3 | not built | unbuilt -- lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1) | unimplemented |
| `PAPI-002` | `INV` | `LogicCommand`, `AppCommand`, `LogicEvent` and UI events MUST NOT be public API contracts. | derived; this spec section 3 | not built | unbuilt -- lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1) | unimplemented |
| `PAPI-003` | `INV` | A programmatic client MUST preserve the collaboration and identity invariants of each resource it opens. | `MACH-002`; this spec section 3 | not built | unbuilt -- lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1) | unimplemented |
| `PAPI-004` | `INV` | A document model or a channel aggregate alone MUST NOT be treated as an opened collaborative session. | derived; this spec section 3 | not built | unbuilt -- lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1) | unimplemented |
| `PAPI-005` | `INV` | A client host MUST preserve the separation between document logic, synchronization and cryptography, and host-specific I/O. | `ARCH-004`; `ARCH-005` | not built | unbuilt -- lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1) | unimplemented |
| `PAPI-006` | `INV` | A programmatic client MUST send only sealed document envelopes and ciphertext to the relay. | `ZK-004`; `MACH-002` | not built | unbuilt -- lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1) | unimplemented |
| `PAPI-007` | `INV` | The CLI, MCP server and language bindings MUST use the same client operations and authorization rules. | derived; this spec section 3 | not built | unbuilt -- lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1) | unimplemented |
| `PAPI-008` | `INV` | A machine process MUST act under an explicit machine identity and grant, never an implicit copy of a human session's authority. | `MACH-001`; `MACH-008` | not built | unbuilt -- lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1) | unimplemented |
| `PAPI-022` | `INV` | The public client MUST provide a coherent resource lifecycle across document, channel and space sessions without requiring them to share one internal session implementation. | derived; this spec section 3 | not built | unbuilt -- lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1) | unimplemented |

### 1.2 Open a document

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PAPI-009` | `POST` | Opening a document MUST return a session handle whose readiness can be observed separately from the request to open it. | this spec section 3 | not built | unbuilt -- lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1) | unimplemented |
| `PAPI-010` | `FRAME` | Opening a document MUST NOT expose its raw CRDT state, peer identity, sequence ledger or transport state to the caller. | this spec section 3 | not built | unbuilt -- lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1) | unimplemented |

### 1.3 Open Murmure resources

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PAPI-019` | `POST` | Opening a Murmure channel MUST return a channel session handle whose readiness can be observed separately from the request to open it. | this spec section 3; `ARCH-121`; `BUS-027` | not built | unbuilt -- lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1) | unimplemented |
| `PAPI-020` | `FRAME` | A channel session MUST encapsulate the channel aggregate and its constituent documents; callers MUST NOT address those documents as independent channel internals. | this spec section 3; `BUS-027` | not built | unbuilt -- lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1) | unimplemented |
| `PAPI-021` | `POST` | Opening a Murmure space MUST return a space session handle, distinct from a document session and a channel session. | this spec section 3; `ARCH-121` | not built | unbuilt -- lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1) | unimplemented |

### 1.4 Read resource content

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PAPI-011` | `POST` | A resource content read MUST return a typed result in product terms, bounded by an explicit range or result limit where the resource can be large. | this spec section 3 | not built | unbuilt -- lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1) | unimplemented |
| `PAPI-012` | `FRAME` | A resource content read MUST NOT change the resource, its collaboration identity or another session's state. | this spec section 3 | not built | unbuilt -- lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1) | unimplemented |

### 1.5 Change resource content

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PAPI-013` | `POST` | A resource content write MUST report whether it was applied locally, persisted locally and acknowledged by the relay as distinct outcomes. | this spec section 3 | not built | unbuilt -- lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1) | unimplemented |
| `PAPI-014` | `FRAME` | A resource content write MUST NOT bypass its engine, session identity gate, role check or local durability policy. | `MACH-002`; this spec section 3 | not built | unbuilt -- lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1) | unimplemented |

### 1.6 Close a resource session

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PAPI-015` | `POST` | Closing a session MUST resolve or report every pending durable write before the session is dropped. | this spec section 3 | not built | unbuilt -- lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1) | unimplemented |
| `PAPI-016` | `FRAME` | Closing a session MUST NOT silently drop an edit accepted by the client. | this spec section 3 | not built | unbuilt -- lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1) | unimplemented |

### 1.7 Observe a resource session

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PAPI-017` | `POST` | A subscription MUST deliver typed lifecycle, content and collaboration events with a documented ordering and overflow policy. | this spec section 3 | not built | unbuilt -- lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1) | unimplemented |
| `PAPI-018` | `FRAME` | A subscription MUST NOT permit an unbounded event queue when its consumer is slow or disconnected. | this spec section 3 | not built | unbuilt -- lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1) | unimplemented |

* **Budget.** None: no performance figure is fixed by this contract. A measured limit belongs in
  `ambre-spec-budgets.md`.
* **Boundary.** `PAPI-006` keeps plaintext and keys on the client endpoint; `ZK-004` keeps the relay
  unable to decrypt.
* **Verification.** 22 `unimplemented`. 0 verified, 0 failing, 0 human-review and 22 unimplemented.
  Every gap lands with the `A programmatic client` Story (`ambre-roadmap.md` post-V1).

---

## 2. WHAT EACH USER SEES

* Two clients edit one shared document. The public API changes neither convergence nor the
  result each peer observes.

| A's operation | B's operation | The converged document | What A sees | What B sees | Test |
|---|---|---|---|---|---|
| A writes one value through the client API | B writes a concurrent value through the interactive editor | Both operations converge under the document's existing CRDT rules | A sees the converged value and its own operation receipt | B sees the same converged value | not built |
| A disconnects after local application | B continues editing while A is offline | A's accepted edit is retained locally and converges after reconnect | A sees pending, then acknowledged or rejected status | B sees the edit only when it is delivered and merged | not built |

---

## 3. MODEL

### The client boundary

* The public client is a facade over each resource's engine and live session. It is neither the
  Logic message protocol nor a server endpoint that reads plaintext.

The current concepts have distinct duties:

- `LogicCommand` is the private UI-to-Logic runtime protocol. It also carries lifecycle, local
  storage, service and view work; its variants are not a public vocabulary.
- `AppCommand` groups Trame, Toile and Prose engine commands, including viewport and presentation
  operations. It is not a product API.
- `DocState` owns one application's document model. It does not own the identity, replay and
  delivery state of a live collaboration.
- `LiveDoc` holds a Trame, Toile or Prose document model with the state its collaborative session
  needs. That state is the role, peer identity, replay/version state, pending dependencies and
  send-window state.
- Murmure does not use `DocState` or `LiveDoc` for its channel runtime. Its `Runtime` owns channel
  aggregates, their constituent documents, opening state, per-document ledgers, read cursors,
  thread and call state, and its own pending work. A channel is addressed as a channel because its
  commands may write one of several constituent documents. A space is a separate resource and is
  also managed by this runtime, although its content is one document.
- Murmure's runtime emits its own effects for UI events, Sync commands, local-store writes and
  attachment previews. The Logic dispatcher fans those effects out to the host queues. The document
  dispatcher has a different state and outcome path.
- The Logic bus is shared: `LogicCommand` carries document commands through `App`, and Murmure
  commands through its `Channel` and `Space` planes. This shared envelope does not make the resource
  models or session implementations identical.

* The extraction keeps those responsibilities. The caller sees product operations and typed
  results; it never constructs a `LiveDoc` or a Murmure `Runtime`, applies raw deltas or sends
  internal Logic messages.

### Public shapes

* These types are the public Rust vocabulary. Their fields and variants are not the internal
  runtime types.

```rust
pub struct Client;
pub struct DocumentSession;
pub struct ChannelSession;
pub struct SpaceSession;
pub struct OperationReceipt;
pub enum OperationState {
    Pending,
    AppliedLocally,
    PersistedLocally,
    Acknowledged,
    Refused,
}
pub enum DocumentEvent {
    Ready,
    Changed,
    AccessChanged,
    ConnectionChanged,
    OperationUpdated,
}
pub enum ChannelEvent;
pub enum SpaceEvent;
pub enum ClientError;
```

- `Client` owns the host runtime and opens authorized resources.
- `DocumentSession` is an opaque capability for one open Trame, Toile or Prose document and its
  granted operations.
- `ChannelSession` is an opaque capability for one Murmure channel aggregate. It hides the
  constituent documents, their identities and their synchronization details.
- `SpaceSession` is an opaque capability for one Murmure space and its catalogue operations. It is
  not interchangeable with `DocumentSession`, even though the space content is one CRDT document.
- `OperationReceipt` distinguishes local application, local persistence and remote acknowledgement
  for content writes; it does not imply that every resource operation has identical completion
  semantics.
- `OperationState` reports pending, completed or refused work without hiding asynchronous completion.
- `DocumentEvent` reports readiness, content changes, role changes, collaboration changes and
  connection state for document sessions.
- `ChannelEvent` and `SpaceEvent` report the corresponding typed Murmure resource events without
  exposing internal channel documents.
- `ClientError` carries a stable code, a safe message and retryability; it carries no plaintext,
  key or credential.

* Operations are resource-specific, never a generic command executor. Trame addresses workbook
  ranges, cells, rows and columns; Toile addresses board objects and order. Prose addresses blocks
  and formatting; Murmure addresses channel messages, threads, calls and space catalogues. A
  Murmure channel is an aggregate over several documents, not a `DocState` variant. A Murmure space
  is one document internally, but its session lifecycle is owned by the Murmure runtime rather than
  the document `LiveDoc` path.

### Session sequence

1. The caller obtains a client configured for a human or machine principal.
2. The client authenticates that principal and resolves its grants.
3. Opening a Trame, Toile or Prose document creates a `DocumentSession`; opening a Murmure
   channel or space creates its corresponding resource session.
4. Each session reports readiness only when the read/write guarantees for that resource hold.
5. A read or write is checked against the session role and machine grant, then passed through that
   resource's engine and session path.
6. The resource session coordinates local persistence and sealed synchronization; the caller
   observes the typed result, receipt where applicable, and events.
7. Closing resolves or reports pending durable work according to that resource's contract.

### Host execution

* The browser host keeps the current worker boundary: Logic owns resource/session decisions; Sync
  owns cryptographic and network execution. A native host needs an equivalent execution context
  and adapters for transport, cryptography and durable storage. It must host both the document
  session path and Murmure's aggregate runtime path, rather than assuming `LiveDoc` covers every
  resource.

* The native design MUST resolve `ARCH-004` and `ARCH-005` before the client is treated as
  portable. It may use a host-owned Sync executor or a portable Sync runtime with browser and
  native adapters. Document logic must not silently own sockets or keys.

---

## 4. SURFACE

### Programmatic entry points

| User action | Surface | Result |
|---|---|---|
| A developer calls Ambre from Rust | Rust client library | Typed client and session operations |
| A user or script invokes an operation from a terminal | CLI | Human-readable or machine-readable result |
| An agent discovers and invokes an Ambre tool | MCP server | Narrow tools mapped to the same client operations |
| A developer uses another language | Language binding | Calls the same Rust client semantics |

### CLI

* The CLI offers explicit resource selection, interactive unlock and non-interactive machine
  credentials. It writes requested files to the selected destination, diagnostics to stderr and
  machine-readable results to stdout. Exit codes and output fields are stable within its version.

### MCP

* MCP exposes narrow tools with typed input and bounded output. Read and write capabilities
  remain distinct. A tool cannot inject an internal command, raw CRDT delta or plaintext relay
  payload. Large results use pagination or continuation.

### Events

| Event | Meaning |
|---|---|
| Session ready | Identity and replay have reached the readiness condition |
| Operation updated | A receipt advanced through local application, persistence or relay acknowledgement |
| Document changed | A local or remote content change was applied |
| Access changed | The role or machine grant changed |
| Connection changed | The session connected, disconnected or resumed |
| Operation refused | A typed error explains why the operation did not complete |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
|---|---|---|
| One stable product API | Publish `LogicCommand` as the API | It exposes UI lifecycle, viewport, local storage and service implementation details as permanent public contracts. |
| One client runtime | Implement document operations separately in the CLI and the WASM application | The two paths would drift in role checks, identity gating, persistence and CRDT handling. |
| The client holds plaintext authority | Add server REST endpoints that read and modify document content | The relay cannot decrypt the document; a server-side plaintext path would break the zero-knowledge boundary. |
| MCP is an adapter | Make MCP the canonical domain API | MCP is a tool protocol. It should not own document semantics, authorization or synchronization. |
| Resource-specific session handles | Return a bare `DocState` or expose Murmure's constituent documents | A model alone lacks the identity, replay, role and delivery state required for collaboration; exposing channel documents would leak the aggregate's internal structure. |
| Narrow product operations | Expose raw CRDT deltas and a generic command executor | This couples callers to storage internals and creates a path around engine validation and authorization. |

---

## 6. NOT BUILT, AND NOT YET RULED

- No public product API defines the operations of Trame, Toile, Prose or Murmure.
- No host-independent session coordinator has been extracted from the Logic dispatch path.
- The public lifecycle and event contracts for `ChannelSession` and `SpaceSession` are not specified
  beyond their distinct resource boundaries.
- The common guarantees shared by document and Murmure sessions, and the guarantees that remain
  resource-specific, have not yet been reduced to a tested host-independent contract.
- The native Sync and cryptographic execution boundary is not settled.
- No public error taxonomy, operation receipt, event ordering or cancellation contract exists.
- No CLI, MCP server or language binding is specified at command/schema level.
- The publication boundary and licence of a distributable client library are not settled.
- The API does not yet define idempotency keys and retry behaviour for writes whose relay result is
  ambiguous.

---

## 7. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| Which machine classes may read, write or receive addressed content; key custody and revocation | `ambre-spec-machine-access.md` |
| What the relay can learn, and which process can decrypt | `ambre-spec-zero-knowledge.md` |
| The role granted to a document member | `ambre-spec-membership.md` |
| The internal Logic message protocol and its serialization | `ambre-spec-message-bus.md` |
| Which thread owns each operation and where network calls leave | `ambre-spec-architecture.md` |
| The document model and CRDT containers of each application | Each application's schema document |
| The internal Murmure channel aggregate, its constituent documents and its session runtime | Murmure engine and feature specifications |
| The wire protocol spoken by the relay | `ambre-spec-server.md` and the protocol specifications |
| The schedule and release scope of the client, CLI and MCP work | `ambre-roadmap.md` |
