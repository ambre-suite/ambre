//! A native `.ambre` file opened from the picker. The header names the
//! application, the payload lands in the local snapshot store, and the page
//! reloads onto it.

use super::*;

/// Open a transient `<input type="file">` for a native `.ambre` file, and open
/// the document it carries (`ambre-spec-docfile.md section 4`).
///
/// The launcher owns this gesture because the file owns the choice of
/// application. At the moment of picking, no document is open and no engine has
/// booted, so the header is what names the owner. That is also why this file
/// reads the container layer rather than an app. `read_ambre_plaintext`
/// migrates an older container or refuses a newer one before anything sees a
/// payload (`DOCFILE-002`, `DOCFILE-003`, `DOCFILE-013`).
///
/// * The payload reaches the engine through the local snapshot store, never
///   through a queue. The path always reloads the page (below), and a
///   queue does not survive that.
/// * The store is where a document's bytes already wait for a boot. The file
///   therefore lands exactly where a refresh would have left them, and the
///   existing restore leg picks it up, schema gate included (`SCHEMA-006`).
///
/// **The reload is unconditional**, where opening a *card* reloads only across
/// render kinds (`route::needs_reload`). Two reasons.
///
/// * The page load fixes the booted `AppView`, so half the files would need a
///   reload anyway.
/// * The restore leg runs at boot, not on a router swap, so a pushState would
///   land on an empty document.
///
/// One path, taken every time, beats two that differ by the byte at offset 5.
pub(crate) fn open_ambre_file_picker(
    toasts: Toasts,
    on_sealed: Callback<ambre_core::Payload<ambre_core::SealedContainer>>,
    opened: RwSignal<Option<OpenedFile>>,
) {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Some(input) = document
        .create_element("input")
        .ok()
        .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
    else {
        return;
    };
    input.set_type("file");
    let _ = input.set_attribute("accept", ambre_chrome::FileAccept::Ambre.as_attr());
    let picker = input.clone();
    let onchange = Closure::<dyn FnMut()>::new(move || {
        if let Some(file) = picker.files().and_then(|fs| fs.get(0)) {
            read_ambre_file(file, toasts, on_sealed, opened);
        }
    });
    input.set_onchange(Some(onchange.as_ref().unchecked_ref()));
    onchange.forget();
    input.click();
}

/// Read `file`, attribute it, persist its payload and navigate to it.
///
/// Every refusal reaches the user by name and leaves the session untouched
/// (`DOCFILE-005`).
///
/// * A file that is not a container.
/// * One this build is too old to read.
/// * One whose type no engine renders.
/// * A snapshot store that did not take the bytes.
///
/// None of them navigates anywhere, so a refused file costs the user a message
/// and nothing else.
fn read_ambre_file(
    file: web_sys::File,
    toasts: Toasts,
    on_sealed: Callback<ambre_core::Payload<ambre_core::SealedContainer>>,
    opened: RwSignal<Option<OpenedFile>>,
) {
    wasm_bindgen_futures::spawn_local(async move {
        let Ok(buf) = wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await else {
            toasts.error(ambre_chrome::commands::tr!(
                "Ambre could not read that file",
                "Ambre n'a pas pu lire ce fichier"
            ));
            return;
        };
        let picked = ambre_core::Payload::<ambre_core::PickedContainer>::new(
            js_sys::Uint8Array::new(&buf).to_vec(),
        );

        // A sealed file is a container of the other lineage, and the version
        // byte alone says which (`DOCFILE-010`). Nothing here can read it: it
        // needs a passphrase this thread must ask for, and a key the Sync
        // worker derives. So the bytes go to the caller's prompt, and the
        // plaintext path below resumes on what comes back (`DOCFILE-015`).
        match ambre_client_core::into_lineage(picked) {
            ambre_core::PickedFile::Sealed(file) => on_sealed.run(file),
            // The switchboard holds the store's seal, and resumes from
            // here (`RESID-025`).
            ambre_core::PickedFile::Plaintext(file) => opened.set(Some(OpenedFile(file))),
        }
    });
}

/// A plaintext container the picker read, on its way to the store's seal.
#[derive(Clone)]
pub(crate) struct OpenedFile(ambre_core::Payload<ambre_core::PlaintextContainer>);

impl OpenedFile {
    /// The container the picker read, handed on to its seal.
    pub(crate) fn into_payload(self) -> ambre_core::Payload<ambre_core::PlaintextContainer> {
        self.0
    }
}

/// Attribute a plaintext container, persist its payload sealed and navigate
/// to it.
///
/// Split from [`read_ambre_file`] because a sealed file reaches exactly this
/// point too, one round trip later and by way of the Sync worker. What it holds
/// is a whole plaintext container, so the two lineages share every step after
/// the seal comes off (`DOCFILE-014`).
pub(crate) fn open_plaintext_container(
    container: ambre_core::Payload<ambre_core::PlaintextContainer>,
    creator: crate::creating::Creator,
    vault: crate::vault::Vault,
) {
    let toasts = creator.toasts;
    let Some(Landing {
        document_id,
        doc_type,
        payload,
    }) = read_container(&container, toasts)
    else {
        return;
    };
    // The payload lands as every copy does, sealed under the session's key.
    let vault_for_tags = vault.clone();
    let claimed = payload.clone();
    vault.seal(
        ambre_bus::RowPlace::Document(document_id, ambre_bus::DocumentRow::Snapshot),
        payload.into_secret(),
        move |sealed| match sealed {
            Some(sealed) => {
                wasm_bindgen_futures::spawn_local(store_container(
                    document_id,
                    doc_type,
                    sealed,
                    claimed,
                    creator,
                    vault_for_tags,
                ));
            }
            None => toasts.error(ambre_chrome::commands::tr!(
                "Sign in to open that file",
                "Connectez-vous pour ouvrir ce fichier"
            )),
        },
    );
}

/// Where an opened file lands: a document of its own, of the type the header
/// names, holding the payload.
#[derive(Debug)]
pub(super) struct Landing {
    /// A fresh identifier, never the one the header names (`DOCFILE-021`).
    pub(super) document_id: Id<Document>,
    pub(super) doc_type: ambre_bus::DocType,
    pub(super) payload: ambre_core::Payload<ambre_core::SnapshotBytes>,
}

/// The document a parsed file lands as.
///
/// A plaintext header is signed by nobody, and a sealed file proves only
/// that its opener knew the passphrase. So the identifier the header names
/// is never trusted. A file naming a document this user holds would replace
/// its local copy and drop its unsent deltas (audit `P50`). The file always
/// lands as a new document, a copy the user can read and share apart
/// (`DOCFILE-021`).
pub(super) fn landing_of(header: ambre_client_core::docfile::AmbreHeader) -> Landing {
    Landing {
        document_id: Id::<Document>::mint(),
        doc_type: header.doc_type,
        payload: header.payload,
    }
}

/// Where the container lands, once this build can render it. A refusal
/// reaches the user by name.
fn read_container(
    container: &ambre_core::Payload<ambre_core::PlaintextContainer>,
    toasts: Toasts,
) -> Option<Landing> {
    let header = match ambre_client_core::docfile::read_ambre_plaintext(container) {
        Ok(header) => header,
        Err(e) => {
            toasts.error(ambre_chrome::commands::trf!(
                "Ambre cannot open that file: {e}",
                "Ambre ne peut pas ouvrir ce fichier\u{a0}: {e}"
            ));
            return None;
        }
    };
    // A type this build knows by name but cannot render draws a refusal here
    // rather than a blank page. `DocType::creatable` is the same predicate
    // the new-document picker offers, so the two cannot disagree.
    if !ambre_bus::DocType::creatable().contains(&header.doc_type) {
        toasts.error(ambre_chrome::commands::trf!(
            "Ambre cannot open a {} yet",
            "Ambre ne peut pas encore ouvrir un {}",
            header.doc_type.generic_label()
        ));
        return None;
    }
    Some(landing_of(header))
}

/// Store a container's sealed payload as the document's copy, have the Logic
/// thread claim its review (`DOCFILE-024`), and navigate to it. The copy lands in the database of the session's user, under the
/// tag of its document (`RESID-036`, `RESID-037`).
async fn store_container(
    document_id: Id<Document>,
    doc_type: ambre_bus::DocType,
    sealed: ambre_core::Payload<ambre_core::SealedRowBytes>,
    payload: ambre_core::Payload<ambre_core::SnapshotBytes>,
    creator: crate::creating::Creator,
    vault: crate::vault::Vault,
) {
    let toasts = creator.toasts;
    let labels = vec![
        ambre_bus::RowLabel::User,
        ambre_bus::RowLabel::Document(document_id),
    ];
    let tags = vault.tagged(labels).await;
    let opened = match tags.as_deref() {
        Some([user, document]) => Some((
            *document,
            ambre_logic::persistence::PersistenceStore::open(user).await,
        )),
        _ => None,
    };
    let (document, store) = match opened {
        Some((document, Ok(Ok(store)))) => (document, store),
        _ => {
            toasts.error(ambre_chrome::commands::tr!(
                "Ambre could not open its local store for that file",
                "Ambre n'a pas pu ouvrir son stockage local pour ce fichier"
            ));
            return;
        }
    };
    // Durable, not fire-and-forget: the navigation below unloads the page,
    // and an open transaction goes with it.
    let committed = store.save_snapshot_committed(&document, sealed).await;
    if committed != Ok(ambre_logic::persistence::Commit::Landed) {
        toasts.error(ambre_chrome::commands::tr!(
            "Ambre could not store that file locally",
            "Ambre n'a pas pu stocker ce fichier localement"
        ));
        return;
    }

    crate::creating::land(
        &creator,
        doc_type,
        document_id,
        payload,
        |doc_type, document_id| {
            let path = crate::route::doc_path(doc_type, document_id);
            if let Some(window) = web_sys::window() {
                let _ = window.location().set_href(&path);
            }
        },
    );
}
