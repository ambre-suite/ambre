# AMBRE -- FEATURE: THE PERSONAL SIDEBAR
**Type:** Vertical (feature)

> Each member arranges the channel list for themselves: groups and order of their own, channels
> muted or hidden, and messages bookmarked. None of it touches what the other members see, and all
> of it follows the member to every device.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The prefix is `MURMURE`, shared with
`ambre-spec-murmure-schema.md` and every feature of this application.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-275` | `INV` | A muted channel, except a direct message, MUST show no unread count. | this spec section 3, mute and hide | `ambre_murmure::ui::sidebar::quiet::tests::a_muted_channel_counts_nothing_but_its_mentions` -- no count, no jump; `ambre_murmure::ui::sidebar::quiet::tests::a_muted_channel_lights_no_space_dot` | none | verified |
| `MURMURE-298` | `INV` | A muted channel MUST still show the mentions of the user. | this spec section 3, mute and hide | `ambre_murmure::ui::sidebar::quiet::tests::a_muted_channel_counts_nothing_but_its_mentions`; `ambre_murmure::ui::sidebar::quiet::tests::a_channel_at_nothing_notifies_of_no_message_and_still_counts_a_mention` | none | verified |
| `MURMURE-1016` | `INV` | A direct message MUST offer two levels alone: every message, and nothing. | this spec section 3, mute and hide | `ambre_murmure::ui::sidebar::quiet::tests::a_direct_message_offers_two_levels_and_counts_while_quiet`; `ambre_app::shell::murmure_regions::a_direct_message_offers_two_levels_and_rings_nothing_at_nothing` -- wasm tier, its dialog shows two rows | none | verified |
| `MURMURE-1019` | `INV` | A direct message MUST count its unread messages at each of its levels. | this spec section 3, mute and hide; `MURMURE-1016` | `ambre_murmure::ui::sidebar::quiet::tests::a_direct_message_offers_two_levels_and_counts_while_quiet` | none | verified |
| `MURMURE-276` | `INV` | A hidden channel MUST stay a channel the user belongs to. | this spec section 3, mute and hide | `ambre_murmure::ui::sidebar::quiet::tests::a_hidden_channel_leaves_the_sidebar_and_stays_a_member`; structural -- a hide writes one entry of the user settings, and no command of the membership | none | verified |
| `MURMURE-277` | `INV` | The personal groups, the order and the bookmarks MUST be the same on every device of the user. | this spec section 3; `SETTINGS-012` | not built | unbuilt -- lands with the `The personal sidebar` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-920` | `CONC` | Two devices that mute or hide two channels apart MUST both keep each choice. | this spec section 3, mute and hide; `SETTINGS-068` | `ambre_logic::settings::tests::two_devices_that_mute_and_hide_two_channels_apart_keep_both` | none | verified |
| `MURMURE-282` | `OBS` | The hide action MUST say that the user stays a member, and offer to leave instead. | this spec section 3, mute and hide | `ambre_app::shell::murmure_regions::the_hide_control_asks_first_and_offers_to_leave` -- wasm tier, the dialog names the membership, and its leave asks the shell to leave the channel | none | verified |
| `MURMURE-979` | `OBS` | The menu of a channel MUST open from its name in the header and from its row, and offer the acts its user is granted. | this spec section 4; `SRV-174` | `ambre_murmure::ui::channel_menu::tests::the_menu_offers_delete_to_whom_the_relay_grants_it`; `ambre_murmure::ui::channel_menu::tests::a_direct_message_offers_a_name_and_a_leave`; `ambre_app::shell::murmure_regions::the_menu_of_a_channel_opens_from_its_name_and_its_row` -- wasm tier, a press and a right click; `ambre_app::shell::murmure_regions::a_private_channel_opens_before_the_user_leaves_it` | none | verified |
| `MURMURE-917` | `OBS` | A muted channel MUST show dimmed in the sidebar. | this spec section 3, mute and hide | `ambre_murmure::ui::sidebar::quiet::tests::a_muted_channel_counts_nothing_but_its_mentions` -- the entry carries its muting; `ambre_app::shell::murmure_regions::the_bell_opens_the_levels_and_a_choice_applies_at_once` -- wasm tier, the entry takes the muted class | none | verified |
| `MURMURE-1021` | `OBS` | The sidebar MUST draw the mentions of a channel at `none` without the colour of a mention, beside a name that is not bold. | this spec section 3, mute and hide; `MURMURE-298` | `ambre_app::shell::murmure_regions::a_channel_at_nothing_counts_a_mention_on_a_faint_badge` -- wasm tier, the badge of `mentions` keeps its colour; `ambre_belt::murmure::tests::opposites::a_channel_at_nothing_still_counts_a_mention` -- a mention written from the list of names reaches the badge | none | verified |
| `MURMURE-982` | `OBS` | The channels the user hid MUST show in a last group, folded at first, whose head counts them and marks no activity. | this spec section 3, mute and hide; `MURMURE-280` | `ambre_murmure::ui::sidebar::quiet::tests::the_hidden_channels_come_last_in_a_folded_group` -- one that mentions the user stays in its own group; `ambre_app::shell::murmure_regions::the_hidden_group_opens_a_channel_and_shows_it_again` -- wasm tier | none | verified |
| `MURMURE-721` | `OBS` | A folded group, but that of the hidden channels, MUST still show the channel the view shows, a channel with a live call and each channel that mentions the user. | this spec section 3, a folded group | `ambre_murmure::ui::sidebar::entries::tests::a_folded_group_keeps_what_the_user_must_not_lose_and_counts_the_rest`; `ambre_app::shell::murmure_regions::a_folded_group_keeps_the_channel_shown_and_counts_the_rest` -- wasm tier | none | verified |
| `MURMURE-722` | `OBS` | The head of a folded group MUST show the count of the channels it hides, and a mark while one of them has activity. | this spec section 3, a folded group | `ambre_murmure::ui::sidebar::entries::tests::a_folded_group_keeps_what_the_user_must_not_lose_and_counts_the_rest`; `ambre_app::shell::murmure_regions::a_folded_group_keeps_the_channel_shown_and_counts_the_rest` -- wasm tier: the count and the mark | none | verified |
| `MURMURE-723` | `INV` | The fold of each group MUST be a setting of the account, in the Murmure section of the settings document. | this spec section 3, a folded group; `1-Foundations/ambre-spec-user-settings.md section 3` (`SETTINGS-003`) | not built | unbuilt -- lands with the `User settings` Story (`ambre-roadmap.md` V1) | unimplemented |
| `MURMURE-725` | `INV` | The head of each group MUST carry an accessible name, take the keyboard focus and carry its expanded state. | this spec section 3, a folded group; `1-Foundations/ambre-spec-accessibility.md section 2` (`CHROME-022`) | `ambre_app::shell::murmure_regions::a_folded_group_keeps_the_channel_shown_and_counts_the_rest` -- wasm tier | none | verified |

### 1.2 Mute a channel

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-278` | `POST` | The choice Mentions MUST set the notification level of the channel to mentions, which mutes it. | this spec section 3, mute and hide; `PUSH-025` | `ambre_app::shell::murmure_regions::the_bell_opens_the_levels_and_a_choice_applies_at_once` -- wasm tier, one change of the level of the channel shown; `ambre_logic::settings::tests::two_devices_that_mute_and_hide_two_channels_apart_keep_both` -- the level lands in the settings document | none | verified |
| `MURMURE-279` | `FRAME` | Muting a channel MUST NOT change its membership. | this spec section 3, mute and hide | `ambre_app::shell::murmure_regions::the_bell_opens_the_levels_and_a_choice_applies_at_once` -- wasm tier, no choice sends a command to the channel or the space | none | verified |
| `MURMURE-918` | `POST` | The choice Every message MUST set the notification level of the channel to all. | this spec section 3, mute and hide | `ambre_app::shell::murmure_regions::the_bell_opens_the_levels_and_a_choice_applies_at_once` -- wasm tier, the choice sends the level all | none | verified |

### 1.3 Hide a channel

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-280` | `POST` | Hiding a channel MUST take it out of its group of the sidebar. | this spec section 3, mute and hide | `ambre_murmure::ui::sidebar::quiet::tests::a_hidden_channel_leaves_the_sidebar_and_stays_a_member`; `ambre_app::shell::murmure_regions::the_hide_control_asks_first_and_offers_to_leave` -- wasm tier, Hide sends the visibility, and the entry leaves | none | verified |
| `MURMURE-281` | `POST` | A hidden channel MUST show in the sidebar while it holds a mention of the user. | this spec section 3, mute and hide | `ambre_murmure::ui::sidebar::quiet::tests::a_hidden_channel_leaves_the_sidebar_and_stays_a_member` -- the mention shows it, and its read hides it again | none | verified |
| `MURMURE-283` | `FRAME` | Hiding a channel MUST NOT change its membership. | this spec section 3, mute and hide | `ambre_app::shell::murmure_regions::the_hide_control_asks_first_and_offers_to_leave` -- wasm tier, Hide sends no command to the channel or the space | none | verified |
| `MURMURE-919` | `POST` | Showing a hidden channel MUST put it back in the sidebar. | this spec section 3, mute and hide | `ambre_murmure::ui::sidebar::quiet::tests::a_hidden_channel_leaves_the_sidebar_and_stays_a_member`; `ambre_app::shell::murmure_regions::the_hide_control_asks_first_and_offers_to_leave` -- wasm tier, the header of a hidden channel offers the show, which sends the visibility at once | none | verified |
| `MURMURE-983` | `POST` | Each row of the hidden group MUST carry a button, drawn with no hover, that shows its channel again. | this spec section 3, mute and hide; `MURMURE-982` | `ambre_app::shell::murmure_regions::the_hidden_group_opens_a_channel_and_shows_it_again` -- wasm tier: a press on the row opens the channel, which stays hidden | none | verified |

### 1.4 Arrange the sidebar

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-284` | `POST` | Moving a channel MUST store its personal group and its position in the user settings. | this spec section 3; `SETTINGS-004` | not built | unbuilt -- lands with the `The personal sidebar` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-285` | `POST` | A personal group MUST be created, renamed and removed by its user alone. | this spec section 3 | not built | unbuilt -- lands with the `The personal sidebar` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-286` | `FRAME` | Arranging the sidebar MUST NOT change the catalogue of a space. | this spec section 3; `MURMURE-032` | not built | unbuilt -- lands with the `The personal sidebar` Story (`ambre-roadmap.md` E5) | unimplemented |

### 1.5 Bookmark a message

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-287` | `POST` | Bookmarking a message MUST store its channel, its segment and its identifier in the user settings. | this spec section 3 | not built | unbuilt -- lands with the `The personal sidebar` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-288` | `FAIL` | Given a bookmark whose message was deleted or expired, or whose channel the user lost, the list MUST show it as gone. | this spec section 3 | not built | unbuilt -- lands with the `The personal sidebar` Story (`ambre-roadmap.md` E5) | unimplemented |
| `MURMURE-289` | `FRAME` | Bookmarking a message MUST NOT change the message. | this spec section 3 | not built | unbuilt -- lands with the `The personal sidebar` Story (`ambre-roadmap.md` E5) | unimplemented |

### 1.6 Fold a group

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-720` | `POST` | A press on the head of a sidebar group MUST fold it, and a second press MUST unfold it. | this spec section 3, a folded group | `ambre_murmure::ui::sidebar::entries::tests::a_press_on_the_head_folds_the_group_and_a_second_unfolds_it`; `ambre_app::shell::murmure_regions::a_folded_group_keeps_the_channel_shown_and_counts_the_rest` -- wasm tier | none | verified |
| `MURMURE-724` | `FRAME` | Folding or unfolding a group MUST NOT change the catalogue of a space, nor move a read cursor. | this spec section 3, a folded group; `MURMURE-286` | `ambre_app::shell::murmure_regions::a_folded_group_keeps_the_channel_shown_and_counts_the_rest` -- wasm tier: a fold sends nothing; structural -- `toggle_fold` sets a signal of the relay | none | verified |

* **Budget.** none of its own: every entry is a small value in the settings document, which the
  row of `ambre-spec-budgets.md section 6` bounds.
* **Boundary.** every choice here lives in the sealed settings document (`SETTINGS-001`). The one
  that leaves it is the notification level of a muted channel, whose copy `ZK-016` bounds.
* **Verification.** 24 `verified`, 8 `unimplemented`: the groups, the order, the bookmarks and the
  fold of a group wait on their stories.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The settings of Alice hold | Alice sees | Test |
|---|---|---|---|---|
| mutes a busy channel | posts in it | the level mentions | no count, no push (`MURMURE-275`, `MURMURE-278`) | `ambre_murmure::ui::sidebar::quiet::tests::a_muted_channel_counts_nothing_but_its_mentions` |
| mutes that channel | mentions her in it | the level mentions | the mention badge, and a push (`MURMURE-298`) | `ambre_murmure::ui::sidebar::quiet::tests::a_muted_channel_counts_nothing_but_its_mentions` |
| hides a channel | mentions her in it | the channel hidden | the channel back in the sidebar (`MURMURE-281`) | `ambre_murmure::ui::sidebar::quiet::tests::a_hidden_channel_leaves_the_sidebar_and_stays_a_member` |
| mutes a channel on her laptop, hides another on her phone | -- | both entries | both choices on both devices (`MURMURE-920`) | `ambre_logic::settings::tests::two_devices_that_mute_and_hide_two_channels_apart_keep_both` |
| moves a channel to a group "Clients" on her laptop | -- | the group and the position | the same group on her phone (`MURMURE-277`) | none |
| bookmarks a message | deletes that message | the bookmark | the bookmark marked gone (`MURMURE-288`) | none |

---

## 3. MODEL

**CRDT containers.** the `murmure` section of the user settings, in
`ambre-spec-murmure-schema.md section 3`: `layout`, `groups` and `bookmarks`. The level of a muted
channel lives in `notify`, owned by `features/ambre-spec-murmure-notifications.md`.

**Mute, hide and leave are three acts.**

| Act | The channel | The key | Traffic | Where it lives |
|---|---|---|---|---|
| mute | stays in the sidebar, dimmed, with its mentions | kept | received | `notify`, set to mentions or none |
| hide | leaves its group until a mention, for the last one | kept | received | `layout`, `hidden` |
| leave | leaves every list | rotated for the others | none | the membership log |

A user who hides a channel and believes they left still receives its traffic, so the hide action
says so and offers to leave (`MURMURE-282`).

**Mute and hide.** Each is one entry per channel in the `murmure` section of the user settings
(`SETTINGS-068`). The key of an entry is a frozen prefix, then the hyphenated identifier of the
channel:

| Entry | Key | Words | Unset means |
|---|---|---|---|
| the notification level | `notify.` and the channel | `all`, `mentions`, `none` | the default of `PUSH-001` |
| the visibility in the sidebar | `visibility.` and the channel | `shown`, `hidden` | shown |

1. The bell of the header and the menu of the channel open one choice of three levels
   (`MURMURE-1015`). Mentions mutes the channel (`MURMURE-278`), and Every message lets it sound
   again (`MURMURE-918`).
2. A channel is muted while its level is `mentions` or `none`. An unset level mutes nothing,
   even when `PUSH-001` makes it mentions: a mute is a choice of the user.
3. A muted channel shows dimmed, and counts its mentions alone (`MURMURE-917`, `MURMURE-275`,
   `MURMURE-298`). At `none` that count takes a faint badge (`MURMURE-1021`). With no mention, it
   has no activity: no count, no space dot, no jump.

   Every message of a direct message is written to the user. So it offers two levels, and it counts
   them all at both (`MURMURE-1016`, `MURMURE-1019`). A direct message at `mentions` reads as every
   message.
4. Hide writes `hidden`, and the channel leaves its group (`MURMURE-280`). The last group lists it,
   folded at first (`MURMURE-982`).
5. A hidden channel shows again while it holds a mention of the user (`MURMURE-281`). Once the
   mention is read, it leaves again. A hidden channel with no mention lights no space dot.
6. The header of the channel shown and its row of the hidden group offer the show, which writes
   `shown` (`MURMURE-919`, `MURMURE-983`).

The view writes neither entry back. A mute or a hide reaches the Logic thread as one
`SettingChange`, and the account answers every device with the new settings. Each channel is its
own last-writer-wins entry, so two devices that set two channels keep both (`MURMURE-920`).

The push of a closed tab reads the same level, and copies it to the relay (`PUSH-025`).

**Personal groups.** A group is the user's own, named by them, and orders the channels they put in
it. It sits beside the categories of a space, which the space admins own. Arranging the sidebar never
writes the catalogue (`MURMURE-286`).

```rust
pub struct PersonalGroupId(Uuid);       // minted by the user's client
pub enum SidebarGroup {
    Category { space: Id<Space>, category: Option<Id<Category>> },
    Personal(PersonalGroupId),          // not built: joins with the personal sidebar
    Private,
    Direct,
    ToJoin,
    Hidden,
}
```

**A bookmark is personal, and a pin is shared.** A bookmark names the channel, the segment and the
message, so the client loads that segment alone to show it (`MURMURE-287`). A pin is an
entry of the channel (`ambre-spec-murmure-pins.md`, `MURMURE-338`).

**A folded group.** Each group of the sidebar folds from its head: a category, the private
channels, the direct messages and the channels to join (`MURMURE-720`). A category is the space's,
and its fold is the user's own, so folding writes no catalogue and moves no cursor
(`MURMURE-724`). A folded group keeps in view what the user must not lose:

1. the channel the view shows;
2. a channel with a live call, which the user may join (`MURMURE-689`);
3. each channel that mentions the user.

Its head counts the channels it hides, with a mark while one of them has activity
(`MURMURE-722`). The fold follows the account, as the fold of the context panel does. Each group keeps
one value in the `murmure` section of the settings (`MURMURE-723`). Until the settings document
exists, a fold lasts the page. The head names itself and carries its expanded state
(`MURMURE-725`).

**Code.**

* `crates/ambre-murmure/src/ui/sidebar/folds.rs` -- the fold of a group;
* `crates/ambre-client-core/src/channel_settings.rs` -- the level, the visibility and their keys;
* `crates/ambre-murmure/src/ui/sidebar/quiet.rs` -- what a mute and a hide change in the list;
* `crates/ambre-murmure/src/chrome/header.rs` -- the mute, the hide and the show of the header.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| the bell, in the header of the channel | the choice of a level: Mentions and Nothing dim the channel, and Every message lets it sound again (`MURMURE-278`, `MURMURE-918`) |
| hide, in the header of the channel | a dialog that the user stays a member, with leave as the other choice (`MURMURE-282`) |
| a press on the head of the hidden group | the channels the user hid, each with a button that shows it again (`MURMURE-982`, `MURMURE-983`) |
| show, in the header of a hidden channel | the channel is back in the sidebar (`MURMURE-919`) |
| a press on the name in the header, a right click or the menu key on a row | the menu of the channel: its members, mute, hide, leave, and delete for an owner (`MURMURE-979`) |
| a drag in the sidebar | the channel moves, within a group or to another (`MURMURE-284`) |
| new group, in the sidebar menu | a group named by the user (`MURMURE-285`) |
| a press on the head of a group | the group folds to the channels it must keep in view, or unfolds (`MURMURE-720`) |
| bookmark, on a message | the message joins the bookmarks view (`MURMURE-287`) |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The personal state lives in the user settings | local storage in the browser | a new device starts empty, and a new device is where the user needs the arrangement most |
| The personal state lives in the user settings | a Murmure document of its own | one user would hold two sealed stores and two sources of truth |
| A folded group keeps the channel shown, a live call and the mentions | a folded group hides every channel | the user would lose the channel they read, a call they could join and a question put to them |
| The fold follows the account | the fold kept per space in its catalogue | the catalogue is shared, and one member folding a category would fold it for every member |
| Mute keeps the mentions | mute silences everything | a user who mutes a busy room still wants to know when someone asks them directly |
| Hide says the user stays a member | hide and leave as one action | a hidden channel keeps its key and its traffic, which a user who meant to leave would not expect |
| One entry per channel, keyed by a prefix and the channel | one nested map per channel in a `layout` map | two devices that create the nested map of one channel at once create two containers, and the map keeps one: the writes into the other are lost |
| A mention shows a hidden channel while it waits | a mention writes the channel back to shown | every device of the user would write the same entry on the same mention, and the view would write settings the user never chose |
| Unmute writes the level all | unmute removes the entry | the default of a large channel is mentions (`PUSH-001`), so an unmute would leave it as quiet as the mute |
| A muted channel counts its mentions alone | a muted channel shows a mark for any message | the mark is what a mute exists to remove from a busy room |

---

## 6. NOT BUILT, AND NOT YET RULED

* **The groups, the order and the bookmarks are not built.** They land with the `The personal
  sidebar` Story (`ambre-roadmap.md` E5).

---

## 7. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| How the settings document is found and shared out | `ambre-spec-user-settings.md` |
| What a notification level does | `features/ambre-spec-murmure-notifications.md` |
| How a member leaves a channel | `features/ambre-spec-murmure-channels.md` |
| Where the sidebar sits at each width | `features/ambre-spec-murmure-layout.md` |
