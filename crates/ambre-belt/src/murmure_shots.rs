//! The Murmure screenshots beside the mockup. The seed writes the space of the Murmure calls
//! mockup under `research/mockups` through the belt relay, as five people write it. The shots
//! then put each state of the app beside the render of that state in the mockup.
//!
//! The seed signs five members in, each in a browser of its own. The user creates the space
//! and its channels, and invites the four others. Each member then writes, reacts and replies
//! through the page, as a person does. Lea starts a call in `#design`, and two members join it.
//!
//! The recipe murmure-shots runs the seed on a database of its own, so each space shows
//! once in the user's sidebar. It then shoots each state of `#seg-state`, on each device and
//! in each theme. Each app shot lands beside the mockup render of the same state. A third
//! image sets the two side by side. A state the app cannot reach yet keeps its render. The
//! app shot beside it shows the closest state the app reaches, and its file name says so.
//!
//! The mockup draws what the app lacks: categories, a private channel and a forum. No control
//! of the app creates them, so the seed leaves them out. The shots then show the gap.

#[cfg(test)]
pub(crate) mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use serde_json::{Value, json};

    use crate::call::Sfu;
    use crate::driver::Browser;
    use crate::murmure::tests::{
        CHANNEL, DOWN, F10, LIVE, ROSTER_WAIT, SHIFT, THREAD, UP, camera_pressed, click_header,
        confirm_key, entry_js, follow, in_call, invite_into_space, message_member, murmure, open,
        open_thread, press, press_header, prompt, reachable, send, set_mute, share_pressed,
        take_keys, typed_and_sent, wait_unread,
    };
    use crate::page::{BOOT, Page, STEP, drag};
    use crate::relay::Relay;

    /// The space of the mockup.
    const SPACE: &str = "North Studio";

    /// The two other spaces of the mockup's switcher: one with an unread message, one quiet.
    const OTHER_SPACES: [&str; 2] = ["Open Collective", "Family"];

    /// The public channels the user creates, in the order of the sidebar.
    const CHANNELS: [&str; 5] = ["general", "design", "roadmap", "ideas", "incidents"];

    /// The channel a member other than the user creates, which the user then has to join.
    const TO_JOIN: &str = "hiring";

    /// The message the thread, the reactions and the summary of the mockup hang on.
    const ROOT: &str = "I pushed v6 of the chrome mockup: the context menu, the tooltips, \
        and the panel docked on the left as an option.";

    /// The five display names of one seed. The dev sign-in derives the keys from the name.
    struct Names {
        me: String,
        lea: String,
        karim: String,
        ines: String,
        tom: String,
    }

    impl Names {
        /// The names the mockup shows. They are the same on every run, so a run needs a
        /// database of its own. Each run would add its spaces to the user's sidebar.
        fn mockup() -> Self {
            Self {
                me: "Michael".to_owned(),
                lea: "L\u{e9}a Martin".to_owned(),
                karim: "Karim Bensa\u{ef}d".to_owned(),
                ines: "In\u{e8}s Roux".to_owned(),
                tom: "Tom Leroy".to_owned(),
            }
        }

        /// The names of the mockup, each with the same fresh suffix, so a run on a shared
        /// database meets no account of an earlier run.
        fn fresh() -> Self {
            let tag = uuid::Uuid::new_v4().simple().to_string();
            let tag = &tag[..6];
            let m = Self::mockup();
            Self {
                me: format!("{} {tag}", m.me),
                lea: format!("{} {tag}", m.lea),
                karim: format!("{} {tag}", m.karim),
                ines: format!("{} {tag}", m.ines),
                tom: format!("{} {tag}", m.tom),
            }
        }
    }

    /// The five pages of one seed, and the SFU of its call.
    struct Cast {
        names: Names,
        me: Page,
        lea: Page,
        karim: Page,
        ines: Page,
        tom: Page,
        relay: Arc<Relay>,
        _sfu: Sfu,
    }

    /// Starts the SFU, the relay and the five pages, each signed in and on Murmure.
    /// `database` names the database of the relay, when the run has one of its own.
    async fn cast(names: Names, database: Option<String>) -> Cast {
        let sfu = Sfu::start(None).await;
        let mut env: Vec<(&str, String)> = sfu.relay_env().to_vec();
        if let Some(url) = database {
            env.push(("DATABASE_URL", url));
        }
        let relay = Arc::new(Relay::start_with(&env).await);
        let (me, lea, karim, ines, tom) = tokio::join!(
            murmure(Arc::clone(&relay), &names.me),
            murmure(Arc::clone(&relay), &names.lea),
            murmure(Arc::clone(&relay), &names.karim),
            murmure(Arc::clone(&relay), &names.ines),
            murmure(Arc::clone(&relay), &names.tom),
        );
        Cast {
            names,
            me,
            lea,
            karim,
            ines,
            tom,
            relay,
            _sfu: sfu,
        }
    }

    /// Presses the list of the canvas `selector`, then moves the focus from message to message
    /// until the live region reads one that holds `text`. With no message focused, the first
    /// `Up` focuses the latest message.
    async fn focus_message(page: &Page, selector: &str, text: &str) {
        focus_message_within(page, selector, text, STEP).await;
    }

    /// As [`focus_message`], for a message that may reach the page within `within`.
    async fn focus_message_within(page: &Page, selector: &str, text: &str, within: Duration) {
        if !shows(page, selector, text, within).await {
            let heard = page.announced().await;
            panic!("no message of {selector} holds {text:?}; the last read {heard:?}");
        }
    }

    /// Whether a message of the canvas `selector` that holds `text` shows within `within`.
    /// The message it finds keeps the focus.
    async fn shows(page: &Page, selector: &str, text: &str, within: Duration) -> bool {
        let deadline = Instant::now() + within;
        loop {
            let at = reachable(page, selector, false).await;
            page.browser.perform(json!([drag(at, at, 0)])).await;
            // A message focused earlier keeps the focus, so the scan walks down to the
            // latest message first, then up.
            for key in [UP].into_iter().chain([DOWN; 12]).chain([UP; 12]) {
                press(page, &[key]).await;
                tokio::time::sleep(Duration::from_millis(200)).await;
                if page.announced().await.contains(text) {
                    return true;
                }
            }
            if Instant::now() >= deadline {
                return false;
            }
        }
    }

    /// Opens the menu of the focused message and runs its action `label`.
    async fn menu_action(page: &Page, label: &str) {
        page.browser
            .perform(json!([{ "type": "key", "id": "keyboard", "actions": [
                { "type": "keyDown", "value": SHIFT },
                { "type": "keyDown", "value": F10 },
                { "type": "keyUp", "value": F10 },
                { "type": "keyUp", "value": SHIFT },
            ]}]))
            .await;
        let label = Value::String(label.to_owned());
        page.browser
            .wait_for(
                &format!("the action {label}"),
                &format!(
                    "const i = [...document.querySelectorAll('.ambre-ctx-item')] \
                       .find(e => e.textContent.includes({label})); \
                     if (!i) return false; i.click(); return true;"
                ),
                STEP,
            )
            .await;
    }

    /// Reacts with the emoji named `emoji` to the message of the channel that holds `text`,
    /// through the menu of the message and the picker.
    async fn react(page: &Page, text: &str, emoji: &str) {
        focus_message(page, CHANNEL, text).await;
        menu_action(page, "Add reaction").await;
        let emoji = Value::String(emoji.to_owned());
        page.browser
            .wait_for(
                &format!("the emoji {emoji} in the picker"),
                &format!(
                    "const b = [...document.querySelectorAll('.murmure-emoji-pick')] \
                       .find(b => b.title === {emoji}); \
                     if (!b) return false; b.click(); return true;"
                ),
                STEP,
            )
            .await;
        page.browser
            .wait_for(
                "the picker closed",
                "const s = document.querySelector('.murmure-emoji-search'); \
                 return !s || !s.checkVisibility();",
                STEP,
            )
            .await;
    }

    /// Types `before`, then `@` and the start of `name`, picks `name` in the list of
    /// mentions with Tab, then types `after` and sends the message.
    async fn send_mention(page: &Page, before: &str, name: &str, after: &str) {
        take_keys(page, CHANNEL).await;
        let keys = |text: &str| -> Vec<Value> {
            text.chars()
                .flat_map(|c| {
                    let k = c.to_string();
                    [
                        json!({ "type": "keyDown", "value": k }),
                        json!({ "type": "keyUp", "value": k }),
                    ]
                })
                .collect()
        };
        let query: String = name.chars().take(4).collect();
        page.browser
            .perform(json!([{ "type": "key", "id": "keyboard",
                "actions": keys(&format!("{before}@{query}")) }]))
            .await;
        let shown = Value::String(name.to_owned());
        page.browser
            .wait_for(
                &format!("{shown} in the list of mentions"),
                &format!(
                    "return [...document.querySelectorAll('.murmure-mention-list .murmure-mention')] \
                       .some(o => o.textContent.includes({shown}));"
                ),
                STEP,
            )
            .await;
        // A press picks the member as a pointer does; the list takes it on `mousedown`.
        page.browser
            .script(
                "const o = [...document.querySelectorAll('.murmure-mention-list .murmure-mention')] \
                   .find(o => o.textContent.includes(arguments[0])); \
                 o.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true })); \
                 return true;",
                json!([name]),
            )
            .await;
        page.browser
            .wait_for(
                &format!("{shown} picked"),
                "return !document.querySelector('ul.murmure-mention-list');",
                STEP,
            )
            .await;
        page.browser
            .perform(json!([{ "type": "key", "id": "keyboard",
                "actions": typed_and_sent(after) }]))
            .await;
    }

    /// The sixteen other participants of the mockup's call of twenty.
    const CROWD: [&str; 16] = [
        "Samia Haddad",
        "No\u{e9} Garnier",
        "Julie Petit",
        "Beno\u{ee}t Faure",
        "Amandine Roy",
        "Hugo Morel",
        "Claire Dubois",
        "Yann Le Gall",
        "Fatou Diallo",
        "Lucas Girard",
        "\u{c9}lise Bonnet",
        "Mathis Lambert",
        "Sarah Cohen",
        "Ad\u{e8}le Fontaine",
        "Victor Chevalier",
        "Zo\u{e9} Mercier",
    ];

    /// The members of the crowd who join the call of the fill shots of twenty.
    const CROWD_IN_CALL: usize = 6;

    /// Whether a seed enrols the crowd of the mockup's call of twenty.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Crowd {
        /// The five members of the mockup alone.
        Without,
        /// The sixteen others of the call of twenty too.
        Twenty,
    }

    /// Signs each member of the crowd in and invites it into the space, and answers the link of
    /// each invite. The seed does it before the call starts: a live call paints the sidebar
    /// again, which closes the invite form. Each browser closes once its member followed the
    /// link, so the seed keeps five browsers open, not twenty-one.
    async fn enrol_crowd(c: &Cast) -> Vec<(&'static str, String)> {
        let mut links = Vec::new();
        for name in CROWD.into_iter().take(CROWD_IN_CALL) {
            let page = murmure(Arc::clone(&c.relay), name).await;
            // The toast of the last invite leaves first, so the next one is the one awaited.
            c.me.browser
                .wait_for(
                    "the toast of the last invite gone",
                    "return ![...document.querySelectorAll('[role=status]')] \
                       .some(t => t.textContent.includes('Invited'));",
                    STEP,
                )
                .await;
            let link = invite_into_space(&c.me, name).await;
            follow(&page, &link).await;
            drop(page);
            links.push((name, link));
        }
        c.me.browser
            .script(
                "document.querySelector('.murmure-invite-link-close')?.click(); return true;",
                json!([]),
            )
            .await;
        links
    }

    /// Joins the live call of the shown channel from its call message.
    async fn join_call(page: &Page) {
        // The menu offers the join once the page read the call it names, so a menu without
        // it closes and opens again.
        let deadline = Instant::now() + ROSTER_WAIT;
        loop {
            focus_message_within(page, CHANNEL, LIVE, ROSTER_WAIT).await;
            page.browser
                .perform(json!([{ "type": "key", "id": "keyboard", "actions": [
                    { "type": "keyDown", "value": SHIFT },
                    { "type": "keyDown", "value": F10 },
                    { "type": "keyUp", "value": F10 },
                    { "type": "keyUp", "value": SHIFT },
                ]}]))
                .await;
            let joined = page
                .browser
                .wait_for(
                    "the menu of the call message",
                    "const i = [...document.querySelectorAll('.ambre-ctx-item')]; \
                     if (!i.length) return null; \
                     const j = i.find(e => e.textContent.includes('Join call')); \
                     if (j) { j.click(); return 'joined'; } return 'other';",
                    STEP,
                )
                .await;
            if joined == json!("joined") {
                break;
            }
            press(page, &["\u{E00C}"]).await;
            assert!(
                Instant::now() < deadline,
                "no menu of the call message offered Join call"
            );
            tokio::time::sleep(Duration::from_millis(700)).await;
        }
        page.browser
            .wait_for(
                "the hang-up control",
                "return !!document.querySelector('.murmure-channel-header .murmure-call-hang-up');",
                STEP,
            )
            .await;
    }

    /// Turns the camera of `page` on.
    async fn camera_on(page: &Page) {
        click_header(page, ".murmure-call-camera").await;
        camera_pressed(page, "true").await;
    }

    /// Seeds the space of the mockup in the order of the mockup's `#design`. The root comes
    /// first, with its reactions and its thread, then two messages of Karim. The call and the
    /// mention land past the user's read cursor. The user shows `#general` at the end.
    async fn seed(c: &Cast, crowd: Crowd) -> Vec<(&'static str, String)> {
        let n = &c.names;
        create_space(&c.me, SPACE, "amber").await;
        for channel in CHANNELS {
            prompt(&c.me, ".murmure-space", "murmure-new-channel", channel).await;
            // Each open sets the user's read cursor, so a later message counts unread
            // (`MURMURE-120`).
            open(&c.me, channel).await;
        }
        for (name, page) in [
            (&n.lea, &c.lea),
            (&n.karim, &c.karim),
            (&n.ines, &c.ines),
            (&n.tom, &c.tom),
        ] {
            let link = invite_into_space(&c.me, name).await;
            follow(page, &link).await;
        }
        other_spaces(c).await;
        let crowd = match crowd {
            Crowd::Twenty => enrol_crowd(c).await,
            Crowd::Without => Vec::new(),
        };
        prompt(&c.lea, ".murmure-space", "murmure-new-channel", TO_JOIN).await;
        open(&c.lea, TO_JOIN).await;

        // #roadmap: four messages the user has not read.
        open(&c.lea, "roadmap").await;
        for text in [
            "Q1 milestones are in the board.",
            "The calls epic moves to February.",
            "Prose comments ship first.",
            "Review on Thursday.",
        ] {
            // Each message shows in Lea's list before the next one is typed, so no two
            // drafts merge. The first message after a join is lost now and then, and the
            // seed then sends it once more and says so.
            send(&c.lea, CHANNEL, text).await;
            if !shows(&c.lea, CHANNEL, text, ROSTER_WAIT).await {
                eprintln!("SEED-LOST {text:?} never showed in the list of its author; sent again");
                send(&c.lea, CHANNEL, text).await;
                focus_message(&c.lea, CHANNEL, text).await;
            }
        }
        wait_unread(&c.me, "roadmap", 4).await;
        // #incidents: two mentions of the user.
        open(&c.karim, "incidents").await;
        send_mention(
            &c.karim,
            "",
            &n.me,
            "the relay restarted at 03:12, see the log.",
        )
        .await;
        send_mention(&c.karim, "", &n.me, "it is back, nothing lost.").await;

        // #design: the user reads it while the root, its reactions and its thread arrive.
        open(&c.me, "design").await;
        for page in [&c.lea, &c.karim, &c.ines, &c.tom] {
            open(page, "design").await;
        }
        send(&c.lea, CHANNEL, ROOT).await;
        for (page, emoji) in [
            (&c.me, "thumbs up"),
            (&c.karim, "thumbs up"),
            (&c.tom, "thumbs up"),
            (&c.ines, "party popper"),
            (&c.tom, "party popper"),
        ] {
            react(page, "chrome mockup", emoji).await;
        }
        for (page, text) in [
            (&c.ines, "The panel on the left works much better for me."),
            (
                &c.me,
                "It is a user setting, shared by the three apps. The side follows the account; \
                 the width stays on the device.",
            ),
            (
                &c.tom,
                "Agreed, as long as the right side stays the default.",
            ),
            (
                &c.karim,
                "Fine by me. And the collapsed state is remembered per app.",
            ),
        ] {
            open_thread(page, "chrome mockup").await;
            send(page, THREAD, text).await;
        }
        send(
            &c.karim,
            CHANNEL,
            "For Murmure we follow the same rule: no docked toolbar. Call controls stay in the \
             channel header.",
        )
        .await;
        send_code(
            &c.karim,
            "The 196 px band holds 4 faces. Beyond that, pages of nine: `MURMURE-654`",
            ".",
        )
        .await;

        // The user reads Karim's last message, then leaves #design: what follows lands past
        // the read cursor.
        focus_message(&c.me, CHANNEL, "MURMURE-654").await;
        open(&c.me, "general").await;
        send(&c.me, CHANNEL, "Welcome to North Studio.").await;

        // The direct messages: one the user read, one still unread.
        message_member(&c.lea, &n.me).await;
        direct_shown(&c.lea).await;
        send(
            &c.lea,
            CHANNEL,
            "Can you look at the tooltips before the review?",
        )
        .await;
        message_member(&c.tom, &n.me).await;
        direct_shown(&c.tom).await;
        send(&c.tom, CHANNEL, "The budget sheet is ready for Thursday.").await;
        open(&c.me, &n.lea).await;
        confirm_key_if_asked(&c.me).await;
        open(&c.me, "general").await;

        // The call: Lea starts it, Karim and Ines join, Lea and Karim turn their camera on.
        for page in [&c.lea, &c.karim, &c.ines, &c.tom] {
            open(page, "design").await;
        }
        click_header(&c.lea, ".murmure-call-start").await;
        c.lea
            .browser
            .wait_for(
                "Lea in her call",
                "return !!document.querySelector('.murmure-channel-header .murmure-call-hang-up');",
                ROSTER_WAIT,
            )
            .await;
        join_call(&c.karim).await;
        join_call(&c.ines).await;
        camera_on(&c.lea).await;
        camera_on(&c.karim).await;
        send_mention(
            &c.ines,
            "",
            &n.me,
            "are you joining us? We are going through the budget sheet in Trame.",
        )
        .await;
        // The link of the last invite stays in the user's toolbar until a press closes it.
        c.me.browser
            .script(
                "document.querySelector('.murmure-invite-link-close')?.click(); return true;",
                json!([]),
            )
            .await;
        crowd
    }

    /// Types `text`, which ends on the backtick that closes its inline code, then `rest` and
    /// Enter. The composer turns a closed marker into its mark at its next frame. A person
    /// types the next key a frame later, and gets the code chip (`MURMURE-197`). The seed
    /// waits that frame, where a run of keys in one action would outpace it.
    async fn send_code(page: &Page, text: &str, rest: &str) {
        take_keys(page, CHANNEL).await;
        let typed: Vec<Value> = text
            .chars()
            .map(String::from)
            .flat_map(|k| {
                [
                    json!({ "type": "keyDown", "value": k }),
                    json!({ "type": "keyUp", "value": k }),
                ]
            })
            .collect();
        page.browser
            .perform(json!([{ "type": "key", "id": "keyboard", "actions": typed }]))
            .await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        page.browser
            .perform(json!([{ "type": "key", "id": "keyboard", "actions": typed_and_sent(rest) }]))
            .await;
    }

    /// Shows the space `space` in the sidebar of `page`, through the switcher.
    async fn show_space(page: &Page, space: &str) {
        let space = Value::String(space.to_owned());
        page.browser
            .wait_for(
                &format!("the space {space} shown"),
                &format!(
                    "const t = document.querySelector('.murmure-space-button'); \
                     if (!t) return false; \
                     const open = t.getAttribute('aria-expanded') === 'true'; \
                     if (t.querySelector('.murmure-space-button-name')?.textContent === {space}) {{ \
                       if (open) t.click(); return true; }} \
                     const o = [...document.querySelectorAll('.murmure-space-row')] \
                       .find(o => o.querySelector('.murmure-space-row-name')?.textContent === {space}); \
                     if (o) o.click(); else if (!open) t.click(); return false;"
                ),
                STEP,
            )
            .await;
    }

    /// Creates the space `name` on `page` through the screen of the switcher, on the colour
    /// `colour` of its palette (`MURMURE-767`).
    async fn create_space(page: &Page, name: &str, colour: &str) {
        let (name, colour) = (
            Value::String(name.to_owned()),
            Value::String(colour.to_owned()),
        );
        page.browser
            .wait_for(
                &format!("the space {name} created"),
                &format!(
                    "const f = document.querySelector('.murmure-new-space-field'); \
                     if (!f) return false; \
                     f.value = {name}; f.dispatchEvent(new Event('input', {{ bubbles: true }})); \
                     document.querySelector(`.murmure-space-swatch[data-colour=\"${{{colour}}}\"]`).click(); \
                     document.querySelector('form.murmure-new-space').requestSubmit(); \
                     return true;"
                ),
                STEP,
            )
            .await;
    }

    /// Invites `invitee` into the open space from `page`, as `invite_into_space` does, for a
    /// member whose key the user already confirmed: no dialog asks again.
    async fn invite_known(page: &Page, invitee: &str) -> String {
        page.browser
            .script(
                "document.querySelector('.murmure-invite-link-close')?.click(); \
                 window.__beltInviteLink = null; return true;",
                json!([]),
            )
            .await;
        prompt(
            page,
            ".murmure-space",
            "murmure-space-invite",
            &format!("{invitee}@dev.local"),
        )
        .await;
        confirm_key_if_asked(page).await;
        page.wait_toast(&format!("Invited {invitee}")).await;
        page.browser
            .wait_for(
                "the invite link in the toolbar",
                "const l = document.querySelector('.murmure-invite-link .ambre-share-link-input'); \
                 if (!l || !l.value) return false; \
                 window.__beltInviteLink = l.value; return true;",
                STEP,
            )
            .await;
        page.invite_link().await
    }

    /// The two other spaces of the switcher. Tom writes in the first, which the user opened
    /// once, so the user holds one unread message there. Each page then shows North Studio.
    async fn other_spaces(c: &Cast) {
        let [collective, family] = OTHER_SPACES;
        create_space(&c.me, collective, "blue").await;
        show_space(&c.me, collective).await;
        prompt(&c.me, ".murmure-space", "murmure-new-channel", "general").await;
        open(&c.me, "general").await;
        let link = invite_known(&c.me, &c.names.tom).await;
        follow(&c.tom, &link).await;
        show_space(&c.tom, collective).await;
        open(&c.tom, "general").await;
        create_space(&c.me, family, "green").await;
        show_space(&c.me, family).await;
        show_space(&c.me, SPACE).await;
        send(&c.tom, CHANNEL, "The grant report is due on Monday.").await;
        show_space(&c.tom, SPACE).await;
    }

    /// Waits until `page` shows a direct message in place of `#design`.
    async fn direct_shown(page: &Page) {
        page.browser
            .wait_for(
                "the direct message shown",
                "const n = document.querySelector('.murmure-channel-name'); \
                 return !!n && !!n.textContent && n.textContent !== 'design';",
                STEP,
            )
            .await;
        page.wait_canvas().await;
    }

    /// Confirms the first sight of a member's key when the dialog asks, and goes on when it
    /// does not ask.
    async fn confirm_key_if_asked(page: &Page) {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let asked = page
            .browser
            .script(
                "return !!document.querySelector('.ambre-tofu-confirm');",
                json!([]),
            )
            .await;
        if asked == json!(true) {
            confirm_key(page).await;
        }
    }

    /// The names of the entries of the user's sidebar, in order.
    async fn entries(page: &Page) -> Vec<String> {
        page.browser
            .script(
                "return [...document.querySelectorAll('.murmure-entry-name')] \
                   .map(e => e.textContent);",
                json!([]),
            )
            .await
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| e.as_str().map(str::to_owned))
            .collect()
    }

    /// The seed of the Murmure screenshots lands what the mockup shows and the app can hold.
    /// The user's sidebar lists the three spaces, the channels and the two direct messages.
    /// It counts four unread messages in `#roadmap` and two mentions in `#incidents`. In
    /// `#design`, the call holds Lea, Karim and Ines, and the root reads its four replies.
    #[tokio::test(flavor = "multi_thread")]
    #[cfg_attr(
        not(feature = "browser"),
        ignore = "needs a build, the SFU, chromedriver and the services; run just test-browser"
    )]
    #[cfg_attr(
        feature = "firefox",
        ignore = "five browsers in one call outrun the Firefox runner of CI"
    )]
    async fn the_seed_holds_the_space_of_the_murmure_mockup() {
        let c = cast(Names::fresh(), None).await;
        seed(&c, Crowd::Without).await;
        let n = &c.names;
        let listed = entries(&c.me).await;
        for name in CHANNELS
            .iter()
            .copied()
            .chain([TO_JOIN, n.lea.as_str(), n.tom.as_str()])
        {
            assert!(listed.iter().any(|e| e == name), "{name} in {listed:?}");
        }
        // The menu of the spaces mounts its rows on the frame after the press,
        // so the read waits for them, then closes the menu.
        let spaces =
            c.me.browser
                .wait_for(
                    "the rows of the space menu",
                    "const b = document.querySelector('.murmure-space-button'); \
                 if (!b) return null; \
                 if (b.getAttribute('aria-expanded') !== 'true') { b.click(); return null; } \
                 const o = [...document.querySelectorAll('.murmure-space-row-name')] \
                   .map(o => o.textContent); \
                 if (o.length === 0) return null; \
                 b.click(); \
                 return o;",
                    STEP,
                )
                .await
                .to_string();
        for space in std::iter::once(SPACE).chain(OTHER_SPACES) {
            assert!(spaces.contains(space), "{space} in {spaces}");
        }
        wait_unread(&c.me, "roadmap", 4).await;
        c.me.browser
            .wait_for(
                "two mentions in incidents",
                &format!(
                    "const e = {}; const m = e && e.querySelector('.murmure-mention-badge'); \
                     return !!m && m.textContent === '2';",
                    entry_js("incidents")
                ),
                STEP,
            )
            .await;
        open(&c.me, "design").await;
        let deadline = Instant::now() + ROSTER_WAIT;
        loop {
            focus_message(&c.me, CHANNEL, LIVE).await;
            let heard = c.me.announced().await;
            if in_call(&heard, &[&n.lea, &n.karim, &n.ines]) {
                break;
            }
            assert!(Instant::now() < deadline, "the call message read {heard:?}");
            tokio::time::sleep(Duration::from_millis(700)).await;
        }
        focus_message(&c.me, CHANNEL, "chrome mockup").await;
        let heard = c.me.announced().await;
        assert!(heard.contains("4 replies"), "{heard}");
    }

    /// One device of the mockup's `#seg-device`, and the viewport the app takes for it.
    pub(crate) struct Device {
        pub(crate) name: &'static str,
        pub(crate) width: u32,
        pub(crate) height: u32,
        pub(crate) mobile: bool,
    }

    /// The desktop of the story, and the inner screen of the mockup's phone frame.
    const DEVICES: [Device; 2] = [
        Device {
            name: "desktop",
            width: 1440,
            height: 900,
            mobile: false,
        },
        Device {
            name: "phone",
            width: 390,
            height: 800,
            mobile: true,
        },
    ];

    /// The themes of the mockup's `#seg-theme` the shots take.
    const THEMES: [&str; 2] = ["light", "dark"];

    /// The states of the mockup's `#seg-state`, in the order the user's page reaches them.
    const STATES: [&str; 6] = ["channel", "band", "fill", "scene", "bubble", "present"];

    /// Where the shots land: an ignored directory, emptied by each run.
    fn shots_dir() -> PathBuf {
        let dir = std::env::var_os("MURMURE_SHOTS").map_or_else(
            || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/murmure-shots"),
            PathBuf::from,
        );
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a directory for the shots");
        dir
    }

    /// Whether the thread panel of `page` shows.
    async fn thread_open(page: &Page) -> bool {
        page.browser
            .script(
                "const c = document.querySelector('#murmure-thread-canvas'); \
                 return !!c && c.getBoundingClientRect().width > 0;",
                json!([]),
            )
            .await
            == json!(true)
    }

    /// Closes the thread of `page` with Escape in its list.
    async fn close_thread(page: &Page) {
        let deadline = Instant::now() + STEP;
        while thread_open(page).await {
            let at = reachable(page, THREAD, false).await;
            page.browser.perform(json!([drag(at, at, 0)])).await;
            press(page, &["\u{E00C}"]).await;
            tokio::time::sleep(Duration::from_millis(300)).await;
            assert!(Instant::now() < deadline, "Escape left the thread open");
        }
    }

    /// The phone shots of `#design` with no thread open. A phone shows one view at a time. So
    /// the shots of the state `channel` show the thread there. These show the channel and its
    /// composer beside the mockup's phone channel. The thread opens again after them.
    async fn phone_channel_shots(
        c: &Cast,
        mockup: &Browser,
        dir: &Path,
        written: &mut Vec<String>,
    ) {
        close_thread(&c.me).await;
        let phone = &DEVICES[1];
        for theme in THEMES {
            emulate(&c.me.browser, phone, theme).await;
            app_theme(&c.me, theme).await;
            tokio::time::sleep(Duration::from_millis(1500)).await;
            let app = capture(&c.me.browser, None).await;
            let render = mockup_shot(mockup, "channel", phone.name, theme, PLAIN).await;
            let stem = format!("channel-no-thread-{}-{theme}", phone.name);
            let name = format!("{stem}.app.png");
            write_pair(dir, &stem, &name, &app, &render);
            written.push(name);
        }
        emulate(&c.me.browser, &DEVICES[0], "light").await;
        open_thread(&c.me, "chrome mockup").await;
    }

    /// Brings the user's page to `state`, and answers the name of the closest state when the
    /// app cannot reach `state` itself.
    async fn reach(c: &Cast, state: &str) -> Option<&'static str> {
        let me = &c.me;
        match state {
            "channel" => {
                open(me, "design").await;
                open_thread(me, "chrome mockup").await;
                None
            }
            "band" => {
                // Escape gives the thread back, and the call band shows above the list.
                close_thread(me).await;
                join_call(&c.tom).await;
                camera_on(&c.tom).await;
                join_call(me).await;
                set_mute(me, "true").await;
                camera_on(me).await;
                None
            }
            "fill" => {
                click_header(me, ".murmure-call-fill").await;
                None
            }
            "scene" => {
                // The band comes back first, so the shot shows what a screen does on its own.
                click_header(me, ".murmure-call-fill").await;
                press_header(&c.ines, ".murmure-call-share").await;
                share_pressed(&c.ines, "true").await;
                None
            }
            "bubble" => {
                // The call follows no member into Prose yet (`MURMURE-726`): the bubble floats
                // over another channel.
                open(me, "general").await;
                Some("bubble-over-a-channel")
            }
            "present" => {
                // Present lands later (`MURMURE-705`): the hook of the gallery build follows
                // Ines, and the banner shows over the channel beside the bubble.
                follow_presenter(me, Some(&c.names.ines)).await;
                Some("bubble-and-banner-over-a-channel")
            }
            other => panic!("no state {other} in the mockup"),
        }
    }

    /// Follows the participant named `name` through the hook of the gallery build, or nobody,
    /// and waits for the banner to show or to leave (`MURMURE-797`).
    async fn follow_presenter(page: &Page, name: Option<&str>) {
        let name = name.map_or(Value::Null, |n| Value::String(n.to_owned()));
        page.browser
            .wait_for(
                "the follow banner",
                &format!(
                    "window.__ambreFollow({name}); \
                     return !!document.querySelector('.murmure-follow') === ({name} !== null);"
                ),
                STEP,
            )
            .await;
    }

    /// Sets the viewport of `browser` to `device` at a device scale of 2, and its colour
    /// scheme to `theme`.
    pub(crate) async fn emulate(browser: &Browser, device: &Device, theme: &str) {
        browser
            .cdp(
                "Emulation.setDeviceMetricsOverride",
                json!({ "width": device.width, "height": device.height,
                    "deviceScaleFactor": 2, "mobile": device.mobile }),
            )
            .await;
        browser
            .cdp(
                "Emulation.setEmulatedMedia",
                json!({ "features": [{ "name": "prefers-color-scheme", "value": theme }] }),
            )
            .await;
    }

    /// Sets the theme of the app to `theme` through the account menu, as a person does. The
    /// page reads the colour scheme of the system at its boot alone (`UI-THREAD-066`).
    pub(crate) async fn app_theme(page: &Page, theme: &str) {
        let now = page
            .browser
            .script(
                "return document.documentElement.getAttribute('data-theme') || 'light';",
                json!([]),
            )
            .await;
        if now == json!(theme) {
            return;
        }
        page.browser
            .script(
                "document.querySelector('.ambre-account-menu .ambre-header-menu-button').click(); \
                 return true;",
                json!([]),
            )
            .await;
        page.browser
            .wait_for(
                "the theme item of the account menu",
                "const i = document.querySelector('.ambre-menu-theme'); \
                 if (!i) return false; i.click(); return true;",
                STEP,
            )
            .await;
        let theme = Value::String(theme.to_owned());
        page.browser
            .wait_for(
                &format!("the theme {theme}"),
                &format!(
                    "return document.documentElement.getAttribute('data-theme') === {theme} \
                       && !document.querySelector('.ambre-menu-theme');"
                ),
                STEP,
            )
            .await;
        // The toast that names the new theme fades before a shot.
        page.browser
            .wait_for(
                "the toast of the theme gone",
                "return ![...document.querySelectorAll('[role=status]')] \
                   .some(t => t.textContent.includes(' theme'));",
                STEP,
            )
            .await;
    }

    /// The PNG bytes of a DevTools capture of `browser`, cut to `clip` when one is given.
    pub(crate) async fn capture(browser: &Browser, clip: Option<Value>) -> Vec<u8> {
        use base64::Engine as _;

        let mut params = json!({ "format": "png" });
        if let Some(clip) = clip {
            params["clip"] = clip;
            params["captureBeyondViewport"] = json!(true);
        }
        let shot = browser.cdp("Page.captureScreenshot", params).await;
        base64::engine::general_purpose::STANDARD
            .decode(shot["data"].as_str().expect("the data of a capture"))
            .expect("a base64 capture")
    }

    /// Opens the mockup in a browser of its own.
    async fn open_mockup() -> Browser {
        let downloads = std::env::temp_dir().join(format!("belt-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&downloads).expect("a download directory");
        let browser = Browser::start(&downloads).await;
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../research/mockups/murmure-calls.html")
            .canonicalize()
            .expect("the Murmure mockup");
        browser.goto(&format!("file://{}", file.display())).await;
        browser
            .cdp(
                "Emulation.setDeviceMetricsOverride",
                json!({ "width": 1440, "height": 1200, "deviceScaleFactor": 2, "mobile": false }),
            )
            .await;
        browser
    }

    /// What the mockup draws beside a state: its list view on a phone, its switcher open, and
    /// a state of its `#seg-sj` toggle.
    #[derive(Clone, Copy)]
    struct Shown {
        /// The phone shows the channel list in place of the channel.
        list: bool,
        /// The space switcher is open.
        switcher: bool,
        /// The state of the screen that creates or joins a space, `off` for none.
        sj: &'static str,
        /// The count of the participants of the call of the mockup's `#seg-count`.
        count: &'static str,
    }

    /// The mockup on its channel, the switcher closed and no screen.
    const PLAIN: Shown = Shown {
        list: false,
        switcher: false,
        sj: "off",
        count: "4",
    };

    /// The mockup with twenty participants in its call.
    const TWENTY: Shown = Shown {
        count: "20",
        ..PLAIN
    };

    /// The render of the mockup in `state`, on `device`, in `theme`: the toggles pressed as
    /// a person presses them, then the stage alone.
    async fn mockup_shot(
        browser: &Browser,
        state: &str,
        device: &str,
        theme: &str,
        shown: Shown,
    ) -> Vec<u8> {
        let rect = browser
            .wait_for(
                "the stage of the mockup",
                &format!(
                    "const press = (seg, v) => document.querySelector(`#${{seg}} button[data-v=\"${{v}}\"]`).click(); \
                     S.pview = {list} ? 'list' : 'channel'; \
                     press('seg-state', {state}); press('seg-device', {device}); \
                     press('seg-theme', {theme}); press('seg-count', {count}); \
                     if ({sj} !== 'off') press('seg-sj', {sj}); \
                     const s = document.getElementById('stage'); \
                     if (!s.firstElementChild) return null; \
                     if ({switcher} && !document.querySelector('.space-pop, .p-sheet')) \
                       document.getElementById('space-btn').click(); \
                     const r = s.getBoundingClientRect(); \
                     return [r.left + scrollX, r.top + scrollY, r.width, r.height];",
                    state = Value::String(state.to_owned()),
                    device = Value::String(device.to_owned()),
                    theme = Value::String(theme.to_owned()),
                    sj = Value::String(shown.sj.to_owned()),
                    count = Value::String(shown.count.to_owned()),
                    list = shown.list,
                    switcher = shown.switcher,
                ),
                STEP,
            )
            .await;
        let f = |i: usize| rect[i].as_f64().expect("a side of the stage");
        // The fonts and the transitions of the mockup settle before the capture.
        tokio::time::sleep(Duration::from_millis(400)).await;
        capture(
            browser,
            Some(json!({ "x": f(0), "y": f(1), "width": f(2), "height": f(3), "scale": 1 })),
        )
        .await
    }

    /// The image that sets `app` on the left and `mockup` on the right, both scaled to the
    /// taller height, on a neutral ground.
    pub(crate) fn side_by_side(app: &[u8], mockup: &[u8]) -> Vec<u8> {
        use image::imageops::FilterType;

        let read = |bytes: &[u8]| {
            image::load_from_memory(bytes)
                .expect("a PNG shot")
                .to_rgba8()
        };
        let (app, mockup) = (read(app), read(mockup));
        let height = app.height().max(mockup.height());
        let scaled = |img: image::RgbaImage| {
            if img.height() == height {
                return img;
            }
            let width =
                u32::try_from(u64::from(img.width()) * u64::from(height) / u64::from(img.height()))
                    .expect("a width that fits");
            image::imageops::resize(&img, width, height, FilterType::Triangle)
        };
        let (app, mockup) = (scaled(app), scaled(mockup));
        let gap = 48;
        let mut out = image::RgbaImage::from_pixel(
            app.width() + gap + mockup.width(),
            height,
            image::Rgba([128, 128, 128, 255]),
        );
        image::imageops::replace(&mut out, &app, 0, 0);
        image::imageops::replace(&mut out, &mockup, i64::from(app.width() + gap), 0);
        let mut png = Vec::new();
        out.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .expect("a PNG encoded");
        png
    }

    /// Writes the app shot `app`, the mockup render `render` and the pair under `stem`.
    pub(crate) fn write_pair(dir: &Path, stem: &str, app_name: &str, app: &[u8], render: &[u8]) {
        std::fs::write(dir.join(app_name), app).expect("the app shot written");
        std::fs::write(dir.join(format!("{stem}.mockup.png")), render)
            .expect("the mockup render written");
        std::fs::write(
            dir.join(format!("{stem}.pair.png")),
            side_by_side(app, render),
        )
        .expect("the pair written");
    }

    /// Opens the space switcher of the user's page, and waits for its list.
    async fn open_switcher(page: &Page) {
        page.browser
            .wait_for(
                "the list of the space switcher",
                "const t = document.querySelector('.murmure-space-button'); \
                 if (!t) return false; \
                 if (t.getAttribute('aria-expanded') === 'true') return true; \
                 t.click(); return false;",
                STEP,
            )
            .await;
    }

    /// Closes what the switcher or the screen of a space left open.
    async fn close_overlays(page: &Page) {
        page.browser
            .wait_for(
                "the switcher and the screen closed",
                "const t = document.querySelector('.murmure-space-button'); \
                 const open = t && t.getAttribute('aria-expanded') === 'true'; \
                 if (open) t.click(); \
                 const d = document.querySelector('dialog.murmure-space-screen[open]'); \
                 if (d) d.querySelector('.murmure-sj-close').click(); \
                 return !open && !d;",
                STEP,
            )
            .await;
    }

    /// Brings a phone back to its channel list: each back control pops one view.
    async fn to_list(page: &Page) {
        page.browser
            .wait_for(
                "the channel list of the phone",
                "const b = [...document.querySelectorAll('.murmure-back')] \
                   .find(b => b.getBoundingClientRect().width > 0); \
                 if (b) { b.click(); return false; } \
                 return document.querySelector('.murmure-space-button').getBoundingClientRect().width > 0;",
                STEP,
            )
            .await;
    }

    /// The shots of the space switcher, taken in the state `channel`: the open switcher of the
    /// app beside the open switcher of the mockup. A phone opens it from its channel list, on a
    /// sheet, as the mockup does (`MURMURE-757`).
    async fn switcher_shots(c: &Cast, mockup: &Browser, dir: &Path, written: &mut Vec<String>) {
        for device in &DEVICES {
            for theme in THEMES {
                emulate(&c.me.browser, device, theme).await;
                app_theme(&c.me, theme).await;
                tokio::time::sleep(Duration::from_millis(1000)).await;
                let shown = Shown {
                    list: device.mobile,
                    switcher: true,
                    sj: "off",
                    count: "4",
                };
                let render = mockup_shot(mockup, "channel", device.name, theme, shown).await;
                if device.mobile {
                    to_list(&c.me).await;
                }
                open_switcher(&c.me).await;
                tokio::time::sleep(Duration::from_millis(400)).await;
                let app = capture(&c.me.browser, None).await;
                let stem = format!("switcher-{}-{theme}", device.name);
                let name = format!("{stem}.app.png");
                write_pair(dir, &stem, &name, &app, &render);
                written.push(name);
                close_overlays(&c.me).await;
            }
        }
        emulate(&c.me.browser, &DEVICES[0], "light").await;
        open(&c.me, "design").await;
        open_thread(&c.me, "chrome mockup").await;
    }

    /// A whole invite link of this relay, whose pin names no inviter of the seed.
    fn stray_link(page: &Page) -> String {
        format!(
            "{}/murmure#inviter=3f9c1e7ad25b4c80e6f1a9d3b7c2e5f08a4d6b1c9e3f7a2d5b8c0e4f6a1d3b9c",
            page.origin
        )
    }

    /// Types `text` into the field `selector` of the user's page.
    async fn type_into(page: &Page, selector: &str, text: &str) {
        page.browser
            .script(
                &format!(
                    "const f = document.querySelector({}); f.value = {}; \
                     f.dispatchEvent(new Event('input', {{ bubbles: true }})); return true;",
                    Value::String(selector.to_owned()),
                    Value::String(text.to_owned())
                ),
                json!([]),
            )
            .await;
    }

    /// Opens the screen that creates or joins a space from the last row of the switcher
    /// (`MURMURE-756`), empty.
    async fn open_screen(page: &Page) {
        close_overlays(page).await;
        open_switcher(page).await;
        page.browser
            .wait_for(
                "the screen of a space open",
                "if (document.querySelector('dialog.murmure-space-screen[open]')) return true; \
                 document.querySelector('.murmure-new-space-toggle')?.click(); return false;",
                STEP,
            )
            .await;
    }

    /// The states of the mockup's `#seg-sj` toggle, in the order the user's page reaches them.
    /// The last one reloads the page.
    const SCREENS: [&str; 5] = ["empty", "filled", "invalid", "created", "expired"];

    /// Brings the user's page to the state `sj` of the screen that creates or joins a space.
    async fn reach_screen(c: &Cast, sj: &str) {
        let me = &c.me;
        match sj {
            "empty" => open_screen(me).await,
            "filled" => {
                open_screen(me).await;
                type_into(me, ".murmure-new-space-field", "Climbing Club").await;
                type_into(me, ".murmure-join-space-field", &stray_link(me)).await;
            }
            "invalid" => {
                open_screen(me).await;
                let link = stray_link(me);
                type_into(me, ".murmure-join-space-field", &link[..link.len() - 48]).await;
                me.browser
                    .script(
                        "document.querySelector('form.murmure-join-space').requestSubmit(); \
                         return true;",
                        json!([]),
                    )
                    .await;
            }
            "created" => {
                open_screen(me).await;
                create_space(me, "Climbing Club", "teal").await;
                show_space(me, "Climbing Club").await;
            }
            "expired" => {
                show_space(me, SPACE).await;
                open_screen(me).await;
                type_into(me, ".murmure-join-space-field", &stray_link(me)).await;
                me.browser
                    .script(
                        "document.querySelector('form.murmure-join-space').requestSubmit(); \
                         return true;",
                        json!([]),
                    )
                    .await;
                me.browser
                    .wait_for(
                        "the screen says the invite no longer opens a space",
                        "return !!document.querySelector( \
                           'dialog.murmure-space-screen[open] .murmure-join-note[data-tone=\"refused\"]');",
                        BOOT,
                    )
                    .await;
            }
            other => panic!("no state {other} of the screen"),
        }
    }

    /// The shots of the screen that creates or joins a space, in each state of `#seg-sj`.
    /// Each state takes each device and each theme (`MURMURE-764` to `MURMURE-774`).
    /// Created shows the new space with its switcher open on a desktop, and its channel list on
    /// a phone, as the mockup does.
    async fn screen_shots(c: &Cast, mockup: &Browser, dir: &Path, written: &mut Vec<String>) {
        for sj in SCREENS {
            reach_screen(c, sj).await;
            for device in &DEVICES {
                for theme in THEMES {
                    emulate(&c.me.browser, device, theme).await;
                    app_theme(&c.me, theme).await;
                    tokio::time::sleep(Duration::from_millis(1000)).await;
                    if sj == "created" {
                        close_overlays(&c.me).await;
                        if device.mobile {
                            to_list(&c.me).await;
                        } else {
                            open_switcher(&c.me).await;
                        }
                        tokio::time::sleep(Duration::from_millis(400)).await;
                    }
                    let shown = Shown {
                        list: device.mobile,
                        switcher: false,
                        sj,
                        count: "4",
                    };
                    let render = mockup_shot(mockup, "channel", device.name, theme, shown).await;
                    let app = capture(&c.me.browser, None).await;
                    let stem = format!("create-join-{sj}-{}-{theme}", device.name);
                    let name = format!("{stem}.app.png");
                    write_pair(dir, &stem, &name, &app, &render);
                    written.push(name);
                }
            }
            emulate(&c.me.browser, &DEVICES[0], "light").await;
            close_overlays(&c.me).await;
        }
    }

    /// The shots of the fill grid of a call of ten other participants, beside the mockup's call
    /// of twenty. Ten is the closest call the session container holds. The crowd then hangs
    /// up.
    async fn twenty_shots(
        c: &Cast,
        crowd: &[(&'static str, String)],
        mockup: &Browser,
        dir: &Path,
        written: &mut Vec<String>,
    ) {
        let mut pages = Vec::new();
        // Twenty browsers in one call outrun the memory of the session container. Ten others
        // still give the grid two pages and their dots.
        for (name, link) in crowd.iter().take(CROWD_IN_CALL) {
            let page = murmure(Arc::clone(&c.relay), name).await;
            follow(&page, link).await;
            open(&page, "design").await;
            // The page reads the live call of the channel before its header offers the join.
            page.browser
                .wait_for(
                    "the crowd member in the call",
                    "const h = '.murmure-channel-header'; \
                     if (document.querySelector(h + ' .murmure-call-hang-up')) return true; \
                     const j = document.querySelector(h + ' .murmure-call-join'); \
                     if (j && !window.__beltJoined) { window.__beltJoined = true; j.click(); } \
                     return false;",
                    ROSTER_WAIT * 2,
                )
                .await;
            pages.push(page);
        }
        c.me.browser
            .wait_for(
                "twenty others in the call",
                "const n = document.querySelector('.murmure-call-count'); \
                 return !!n && n.textContent === '11';",
                ROSTER_WAIT,
            )
            .await;
        for device in &DEVICES {
            for theme in THEMES {
                emulate(&c.me.browser, device, theme).await;
                app_theme(&c.me, theme).await;
                tokio::time::sleep(Duration::from_millis(1500)).await;
                let app = capture(&c.me.browser, None).await;
                let render = mockup_shot(mockup, "fill", device.name, theme, TWENTY).await;
                let stem = format!("fill-20-{}-{theme}", device.name);
                let app_name = format!("{stem}.app-closest-fill-10.png");
                write_pair(dir, &stem, &app_name, &app, &render);
                written.push(app_name);
            }
        }
        emulate(&c.me.browser, &DEVICES[0], "light").await;
        for page in &pages {
            click_header(page, ".murmure-call-hang-up").await;
        }
        c.me.browser
            .wait_for(
                "the crowd out of the call",
                "const n = document.querySelector('.murmure-call-count'); \
                 return !!n && n.textContent === '5';",
                ROSTER_WAIT,
            )
            .await;
    }

    /// The recipe murmure-shots runs this test. The seed writes to the database that
    /// `SHOTS_DATABASE_URL` names. Each state, device and theme then writes its app shot, its
    /// mockup render and the pair into the shots directory of the target.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "writes the Murmure screenshots for a person; run just murmure-shots"]
    async fn write_the_murmure_shots() {
        let database = std::env::var("SHOTS_DATABASE_URL").expect(
            "SHOTS_DATABASE_URL names an empty database: run just murmure-shots, which makes one",
        );
        let dir = shots_dir();
        let c = cast(Names::mockup(), Some(database)).await;
        let crowd = seed(&c, Crowd::Twenty).await;
        let mockup = open_mockup().await;
        let mut written = Vec::new();
        for state in STATES {
            let closest = reach(&c, state).await;
            for device in &DEVICES {
                for theme in THEMES {
                    emulate(&c.me.browser, device, theme).await;
                    app_theme(&c.me, theme).await;
                    // The page lays out the new viewport and paints its canvases again.
                    tokio::time::sleep(Duration::from_millis(1500)).await;
                    let app = capture(&c.me.browser, None).await;
                    let render = mockup_shot(&mockup, state, device.name, theme, PLAIN).await;
                    let stem = format!("{state}-{}-{theme}", device.name);
                    let app_name = closest.map_or_else(
                        || format!("{stem}.app.png"),
                        |near| format!("{stem}.app-closest-{near}.png"),
                    );
                    write_pair(&dir, &stem, &app_name, &app, &render);
                    written.push(app_name);
                }
            }
            emulate(&c.me.browser, &DEVICES[0], "light").await;
            if state == "present" {
                follow_presenter(&c.me, None).await;
            }
            if state == "channel" {
                switcher_shots(&c, &mockup, &dir, &mut written).await;
                phone_channel_shots(&c, &mockup, &dir, &mut written).await;
            }
        }
        // The call of ten others comes after every state of the call. It is the heaviest, and a
        // failure there leaves the other shots of the call written. The share stops, so the
        // filled call shows its grid. The screen that creates a space loads the page again, which
        // leaves the call, so it comes after.
        open(&c.me, "design").await;
        press_header(&c.ines, ".murmure-call-share").await;
        share_pressed(&c.ines, "false").await;
        twenty_shots(&c, &crowd, &mockup, &dir, &mut written).await;
        screen_shots(&c, &mockup, &dir, &mut written).await;
        println!(
            "MURMURE-SHOTS {}",
            json!({ "dir": dir.display().to_string(), "app": written })
        );
    }
}
