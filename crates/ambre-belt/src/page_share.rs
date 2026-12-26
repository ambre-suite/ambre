//! The share dialog of a page: a member named, their role, and the invite
//! link.

use super::*;

impl Page {
    /// Invites the user `name` to the open document as an editor, through the
    /// share dialog, and confirms the first sight of their key. Waits until
    /// the member list shows them. The invite link the dialog shows is kept
    /// for [`Page::invite_link`].
    pub async fn share_with(&self, name: &str) {
        self.share_as(name, "editor").await;
    }

    /// [`Page::share_with`], under the `role` of the dialog's list.
    pub async fn share_as(&self, name: &str, role: &str) {
        let name = Value::String(name.to_owned());
        let role = Value::String(role.to_owned());
        self.browser
            .wait_for(
                "the share dialog",
                &format!(
                    "const i = document.querySelector('.ambre-share-input'); \
                     if (!i || !i.checkVisibility()) {{ \
                       document.querySelector('.ambre-header-end .ambre-primary-button').click(); \
                       return false; }} \
                     i.value = {name}; \
                     i.dispatchEvent(new Event('input', {{ bubbles: true }})); \
                     const r = document.querySelector('.ambre-share-invite select'); \
                     r.value = {role}; \
                     r.dispatchEvent(new Event('change', {{ bubbles: true }})); \
                     document.querySelector('.ambre-share-invite').requestSubmit(); \
                     return true;"
                ),
                STEP,
            )
            .await;
        self.browser
            .wait_for(
                "the key confirmation",
                "const b = document.querySelector('.ambre-tofu-confirm'); \
                 if (!b) return false; b.click(); return true;",
                STEP,
            )
            .await;
        self.browser
            .wait_for(
                &format!("{name} among the members"),
                &format!(
                    "if (![...document.querySelectorAll('.ambre-share-member-name')] \
                       .some(e => e.textContent.includes({name}))) return false; \
                     const l = document.querySelector('.ambre-share-link-input'); \
                     if (!l || !l.value) return false; \
                     window.__beltInviteLink = l.value; \
                     document.querySelector('.ambre-share-panel .ambre-dialog-actions button').click(); \
                     return true;"
                ),
                STEP,
            )
            .await;
    }

    /// Gives the member `name` another `role` from the share dialog, then
    /// closes it.
    pub async fn give_role(&self, name: &str, role: &str) {
        let (name, role) = (json!(name), json!(role));
        self.browser
            .wait_for(
                &format!("the role {role} for {name}"),
                &format!(
                    "const row = [...document.querySelectorAll('.ambre-share-members li')] \
                       .find(e => e.textContent.includes({name})); \
                     if (!row || !row.checkVisibility()) {{ \
                       document.querySelector('.ambre-header-end .ambre-primary-button').click(); \
                       return false; }} \
                     const s = row.querySelector('select'); \
                     s.value = {role}; \
                     s.dispatchEvent(new Event('change', {{ bubbles: true }})); \
                     document.querySelector('.ambre-share-panel .ambre-dialog-actions button').click(); \
                     return true;"
                ),
                STEP,
            )
            .await;
    }

    /// The path and the fragment of the invite link that the last
    /// [`Page::share_with`] read off the dialog. The link is the document's
    /// route, pinned to this page's user as the inviter (`SYNC-208`). An open with no link fails
    /// closed (`SYNC-210`).
    pub async fn invite_link(&self) -> String {
        self.browser
            .wait_for("the invite link", "return !!window.__beltInviteLink;", STEP)
            .await;
        let link = self
            .browser
            .script(
                "const u = new URL(window.__beltInviteLink); return u.pathname + u.hash;",
                json!([]),
            )
            .await;
        link.as_str().expect("an invite link").to_owned()
    }

    /// Opens the share dialog, presses its copy button with the pointer, as a
    /// hand does, and answers what the clipboard then holds. A click a script
    /// dispatches carries no user activation, and Firefox refuses a clipboard
    /// write without one (`SYNC-245`).
    pub async fn copy_invite_link(&self) -> String {
        let at = self
            .browser
            .wait_for(
                "the copy button of the invite link",
                "const b = document.querySelector('.ambre-share-link-copy'); \
                 if (!b || !b.checkVisibility()) { \
                   document.querySelector('.ambre-header-end .ambre-primary-button').click(); \
                   return null; } \
                 b.scrollIntoView(); \
                 const r = b.getBoundingClientRect(); \
                 return [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)];",
                STEP,
            )
            .await;
        let (x, y) = (at[0].as_i64().unwrap_or(0), at[1].as_i64().unwrap_or(0));
        self.browser
            .perform(json!([{ "type": "pointer", "id": "mouse",
                "parameters": { "pointerType": "mouse" }, "actions": [
                    { "type": "pointerMove", "x": x, "y": y },
                    { "type": "pointerDown", "button": 0 },
                    { "type": "pointerUp", "button": 0 },
                ] }]))
            .await;
        let outcome = self
            .browser
            .wait_for(
                "the outcome of the copy",
                "const o = document.querySelector('.ambre-share-link-outcome'); \
                 return o && o.textContent ? o.textContent : null;",
                STEP,
            )
            .await;
        assert_eq!(outcome, json!("Copied"), "the copy did not land");
        self.browser.permit("clipboard-read").await;
        let held = self
            .browser
            .script_async(
                "const done = arguments[0]; \
                 navigator.clipboard.readText().then(done).catch(e => done('refused: ' + e.name));",
                json!([]),
            )
            .await;
        held.as_str().expect("the text of the clipboard").to_owned()
    }
}
