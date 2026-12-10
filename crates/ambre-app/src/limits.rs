// ambre-app/src/limits.rs
// ============================================================================
// The limits of the instance as the client shows them: the space used, the
// expiry of a document, and the words of each. `ambre-spec-launcher.md`
// section 2 and `ambre-spec-shell.md` hold the rules.
// `research/mockups/launcher.html` and `shared-chrome.html` draw them. The
// rules here are pure, so the host tier tests them; the views bind them.
// ============================================================================

use ambre_bus::StorageUse;
use ambre_core::{Count, Instant, Ms, Octets, Relayed, Sec, TimeSpan, UnixMs};

/// One day of the relay's clock, in milliseconds.
const DAY: TimeSpan<Ms> = TimeSpan::<Ms>::new(24 * 3600 * 1000);

/// The warning window before the relay deletes a document, the row of
/// `ambre-spec-budgets.md` section 8. Inside it, the expiry counts the days
/// in the accent colour (`CHROME-480`, `CHROME-488`, `CHROME-533`).
pub(crate) const WARNING_WINDOW: TimeSpan<Ms> = DAY.times(7);

/// What the expiry of a document shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Expiry {
    /// Outside the warning window: the date of the deletion.
    Kept(Date),
    /// Inside the warning window: the days left, and the date.
    Soon { days: Count<Days>, on: Date },
}

/// A count of whole days.
pub(crate) enum Days {}

impl ambre_core::NarrowCount for Days {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Days");
}

/// A calendar day of the relay's clock, read in UTC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Date {
    year: i64,
    month: Month,
    day: u32,
}

/// A month of the year.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Month {
    Jan,
    Feb,
    Mar,
    Apr,
    May,
    Jun,
    Jul,
    Aug,
    Sep,
    Oct,
    Nov,
    Dec,
}

impl Month {
    const ALL: [Self; 12] = [
        Self::Jan,
        Self::Feb,
        Self::Mar,
        Self::Apr,
        Self::May,
        Self::Jun,
        Self::Jul,
        Self::Aug,
        Self::Sep,
        Self::Oct,
        Self::Nov,
        Self::Dec,
    ];

    /// The short name the mockups write: `Jan`, `Dec`.
    fn short(self) -> &'static str {
        match self {
            Self::Jan => ambre_chrome::commands::tr!("Jan", "janv."),
            Self::Feb => ambre_chrome::commands::tr!("Feb", "f\u{e9}vr."),
            Self::Mar => ambre_chrome::commands::tr!("Mar", "mars"),
            Self::Apr => ambre_chrome::commands::tr!("Apr", "avr."),
            Self::May => ambre_chrome::commands::tr!("May", "mai"),
            Self::Jun => ambre_chrome::commands::tr!("Jun", "juin"),
            Self::Jul => ambre_chrome::commands::tr!("Jul", "juil."),
            Self::Aug => ambre_chrome::commands::tr!("Aug", "ao\u{fb}t"),
            Self::Sep => ambre_chrome::commands::tr!("Sep", "sept."),
            Self::Oct => ambre_chrome::commands::tr!("Oct", "oct."),
            Self::Nov => ambre_chrome::commands::tr!("Nov", "nov."),
            Self::Dec => ambre_chrome::commands::tr!("Dec", "d\u{e9}c."),
        }
    }
}

impl Date {
    /// The UTC day `at` falls in. The civil calendar of days since the Unix
    /// epoch, by the algorithm of Howard Hinnant.
    pub(crate) fn of(at: Instant<Relayed>) -> Self {
        let days = i64::try_from(at.get() / DAY.get()).unwrap_or(i64::MAX);
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = u32::try_from(doy - (153 * mp + 2) / 5 + 1).unwrap_or(1);
        let month_index = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = yoe + era * 400 + i64::from(month_index <= 2);
        let month = usize::try_from(month_index - 1)
            .ok()
            .and_then(|i| Month::ALL.get(i).copied())
            .unwrap_or(Month::Jan);
        Self { year, month, day }
    }

    /// The day and the month, as a row and the header write them: `2 Jan`.
    pub(crate) fn short(self) -> String {
        [&self.day.to_string(), "\u{a0}", self.month.short()].concat()
    }

    /// The day, the month and the year, as a sentence writes them:
    /// `3 Dec 2026`.
    pub(crate) fn long(self) -> String {
        [&self.short(), "\u{a0}", &self.year.to_string()].concat()
    }
}

/// What the expiry `expires_at` shows at `now`. Inside the warning window it
/// counts the days left, rounded up. It never counts fewer than one: the
/// relay deletes on its next pass, not before the date.
pub(crate) fn expiry(expires_at: Instant<Relayed>, now: Instant<UnixMs>) -> Expiry {
    let on = Date::of(expires_at);
    let left = TimeSpan::<Ms>::new(expires_at.get().saturating_sub(now.get()));
    if left > WARNING_WINDOW {
        return Expiry::Kept(on);
    }
    let days = (left.get().saturating_add(DAY.get() - 1) / DAY.get()).max(1);
    Expiry::Soon {
        days: Count::<Days>::new(u32::try_from(days).unwrap_or(u32::MAX)),
        on,
    }
}

impl Expiry {
    /// The words of the chip: `Kept until 2 Jan`, or `Deleted in 3 days`
    /// (`CHROME-479`, `CHROME-480`, `CHROME-488`).
    pub(crate) fn chip(self) -> String {
        match self {
            Self::Kept(on) => [
                ambre_chrome::commands::tr!("Kept until ", "Conserv\u{e9} jusqu'au "),
                &on.short(),
            ]
            .concat(),
            Self::Soon { days, .. } => days_left(days, DaysWords::Deleted),
        }
    }

    /// Whether the expiry falls inside the warning window.
    pub(crate) fn is_soon(self) -> bool {
        matches!(self, Self::Soon { .. })
    }

    /// The tooltip: the date, the rule of the instance, and the way out
    /// inside the window.
    pub(crate) fn tooltip(self, retention: Option<TimeSpan<Sec>>) -> String {
        match self {
            Self::Kept(_) => retention.map(rule_sentence).unwrap_or_default(),
            Self::Soon { .. } => [
                &retention.map(|r| self.sheet_lead(r)).unwrap_or_default(),
                ambre_chrome::commands::tr!(
                    " Export it to keep a copy.",
                    " Exportez-le pour en garder une copie."
                ),
            ]
            .concat(),
        }
    }
}

impl Expiry {
    /// The line that heads the document sheet of a phone (`CHROME-481`):
    /// `Kept until 8 Jan 2027: this instance deletes a document 30 days
    /// after its creation.`, or `Deleted on` and the date inside the
    /// warning window.
    pub(crate) fn sheet_lead(self, retention: TimeSpan<Sec>) -> String {
        let (lead, on) = match self {
            Self::Kept(on) => (
                ambre_chrome::commands::tr!("Kept until ", "Conserv\u{e9} jusqu'au "),
                on,
            ),
            Self::Soon { on, .. } => (
                ambre_chrome::commands::tr!("Deleted on ", "Supprim\u{e9} le "),
                on,
            ),
        };
        [
            lead,
            &on.long(),
            ambre_chrome::commands::tr!(": ", "\u{a0}: "),
            &rule_clause(retention),
        ]
        .concat()
    }
}

/// Which sentence a count of days left takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DaysWords {
    /// `Deleted in 3 days`, the chip of a row or of the header.
    Deleted,
    /// `3 days`, the short chip of a phone header.
    Bare,
}

/// The days left, in the words `words` asks for.
pub(crate) fn days_left(days: Count<Days>, words: DaysWords) -> String {
    let n = days.get();
    let lead = match words {
        DaysWords::Deleted => ambre_chrome::commands::tr!("Deleted in ", "Supprim\u{e9} dans "),
        DaysWords::Bare => "",
    };
    let unit = if n == 1 {
        ambre_chrome::commands::tr!(" day", " jour")
    } else {
        ambre_chrome::commands::tr!(" days", " jours")
    };
    [lead, &n.to_string(), unit].concat()
}

/// The whole days of a retention.
pub(crate) fn retention_days(span: TimeSpan<Sec>) -> Count<Days> {
    Count::<Days>::new(u32::try_from(span.get() / (24 * 3600)).unwrap_or(u32::MAX))
}

/// The rule of the instance in one sentence: `This instance deletes a
/// document 30 days after its creation.` (`CHROME-532`).
pub(crate) fn rule_sentence(span: TimeSpan<Sec>) -> String {
    [
        ambre_chrome::commands::tr!(
            "This instance deletes a document ",
            "Cette instance supprime un document "
        ),
        &rule_tail(span),
    ]
    .concat()
}

/// The days of the rule and the end of its sentence.
fn rule_tail(span: TimeSpan<Sec>) -> String {
    [
        &retention_days(span).get().to_string(),
        ambre_chrome::commands::tr!(
            " days after its creation.",
            " jours apr\u{e8}s sa cr\u{e9}ation."
        ),
    ]
    .concat()
}

/// The rule as a clause after a colon: `this instance deletes a document 30
/// days after its creation.`
pub(crate) fn rule_clause(span: TimeSpan<Sec>) -> String {
    [
        ambre_chrome::commands::tr!(
            "this instance deletes a document ",
            "cette instance supprime un document "
        ),
        &rule_tail(span),
    ]
    .concat()
}

/// A count of bytes as the limits write it, in decimal units: `38 MB`,
/// `1.2 GB`. A count under a megabyte reads in kilobytes, rounded up, so a
/// byte stored never reads as nothing.
pub(crate) fn size(bytes: Count<Octets>) -> String {
    const KB: Count<Octets> = Count::<Octets>::new(1_000);
    const MB: Count<Octets> = Count::<Octets>::new(1_000_000);
    const GB: Count<Octets> = Count::<Octets>::new(1_000_000_000);
    let n = bytes.get();
    let (whole, tenth, unit) = if bytes < MB {
        (n.saturating_add(KB.get() - 1) / KB.get(), None, "\u{a0}KB")
    } else if bytes < GB {
        (n.saturating_add(MB.get() / 2) / MB.get(), None, "\u{a0}MB")
    } else {
        let tenths = n.saturating_add(GB.get() / 20) / (GB.get() / 10);
        (tenths / 10, Some(tenths % 10), "\u{a0}GB")
    };
    let tenth = tenth
        .map(|t| [".", &t.to_string()].concat())
        .unwrap_or_default();
    [&whole.to_string(), tenth.as_str(), unit].concat()
}

/// `Storage: 38 MB of 200 MB used`, the first line of the space
/// (`CHROME-484`, `CHROME-531`).
pub(crate) fn used_line(space: StorageUse) -> String {
    [
        &size(space.stored),
        ambre_chrome::commands::tr!(" of ", " sur "),
        &size(space.cap),
    ]
    .concat()
}

/// What follows the space used: the space left, or the way out once the cap
/// is reached.
pub(crate) fn left_line(space: StorageUse) -> String {
    if space.is_full() {
        ambre_chrome::commands::tr!(
            "Delete a document you own to free space.",
            "Supprimez un document dont vous \u{ea}tes propri\u{e9}taire pour lib\u{e9}rer de l'espace."
        )
        .to_owned()
    } else {
        [
            &size(space.left()),
            ambre_chrome::commands::tr!(" left.", " restants."),
        ]
        .concat()
    }
}

/// The share of the cap the user holds, in whole percent, held at 100.
pub(crate) fn percent(space: StorageUse) -> u64 {
    if space.cap.get() == 0 {
        return 100;
    }
    let cap = space.cap.get();
    let stored = space.stored.get().min(cap);
    // Under 2^57 bytes the product fits; past it, the share reads by the
    // hundredth of the cap.
    stored
        .checked_mul(100)
        .map_or_else(|| stored / (cap / 100).max(1), |n| n / cap)
        .min(100)
}

/// What the line of the space ends on.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SpaceTail {
    /// Nothing: the foot gives the space left on a line of its own.
    None,
    /// The space left, or the way out on a line below once the cap is
    /// reached: the avatar menu (`CHROME-484`).
    Left,
}

/// `Storage: 38 MB of 200 MB used`, with the tail `tail` asks for.
#[cfg(target_arch = "wasm32")]
pub(crate) fn space_view(space: StorageUse, tail: SpaceTail) -> leptos::prelude::AnyView {
    use leptos::prelude::*;
    let head = ambre_chrome::commands::tr!("Storage: ", "Stockage\u{a0}: ");
    let used = used_line(space);
    let end = match (tail, space.is_full()) {
        (SpaceTail::None, _) => None,
        (SpaceTail::Left, true) => Some(view! { <br />{left_line(space)} }.into_any()),
        (SpaceTail::Left, false) => Some(
            [", ", left_line(space).trim_end_matches('.')]
                .concat()
                .into_any(),
        ),
    };
    view! { <div>{head}<b>{used}</b>{ambre_chrome::commands::tr!(" used", " utilis\u{e9}s")}{end}</div> }
        .into_any()
}

/// One line of plain words.
#[cfg(target_arch = "wasm32")]
pub(crate) fn plain_line(words: String) -> leptos::prelude::AnyView {
    use leptos::prelude::*;
    view! { <div>{words}</div> }.into_any()
}

/// Which notice of the limits sits above the list.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoticeKind {
    /// Documents inside the warning window (`CHROME-533`).
    Soon,
    /// The cap of the user is reached (`CHROME-582`).
    Full,
}

/// A notice above the list: an icon, its words in bold, then `body`.
#[cfg(target_arch = "wasm32")]
pub(crate) fn notice(
    kind: NoticeKind,
    body: Vec<leptos::prelude::AnyView>,
) -> leptos::prelude::AnyView {
    use leptos::prelude::*;
    let (class, icon, head) = match kind {
        NoticeKind::Soon => (
            "ambre-home-notice ambre-home-notice-soon",
            icondata::LuClock,
            ambre_chrome::commands::tr!(
                "Deleted within 7 days:",
                "Supprim\u{e9}s sous 7 jours\u{a0}:"
            ),
        ),
        NoticeKind::Full => (
            "ambre-home-notice ambre-home-notice-full",
            icondata::LuCloudOff,
            ambre_chrome::commands::tr!("Storage full:", "Stockage plein\u{a0}:"),
        ),
    };
    view! {
        <div class=class role="status">
            <leptos_icons::Icon icon=icon />
            <div><b>{head}</b>{body}</div>
        </div>
    }
    .into_any()
}

/// Where an expiry chip sits.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChipPlace {
    /// The last column of a row of the home (`CHROME-488`).
    Row,
    /// The header of a document, after the sync state (`CHROME-479`).
    Header,
}

/// The chip of the expiry `at` under the retention `retention`. A phone
/// header drops the lead words, so it reads the days left alone
/// (`CHROME-481`).
#[cfg(target_arch = "wasm32")]
pub(crate) fn chip_view(
    at: Instant<Relayed>,
    retention: TimeSpan<Sec>,
    place: ChipPlace,
) -> leptos::prelude::AnyView {
    use leptos::prelude::*;
    let now = Instant::<UnixMs>::new(js_sys::Date::now() as u64);
    let shown = expiry(at, now);
    let title = shown.tooltip(Some(retention));
    let soon = shown.is_soon();
    match place {
        ChipPlace::Row => {
            let class = if soon {
                "ambre-home-chip ambre-home-chip-soon"
            } else {
                "ambre-home-chip"
            };
            view! {
                <span class="ambre-home-meta ambre-home-expiry"><span class=class title=title>{shown.chip()}</span></span>
            }
            .into_any()
        }
        ChipPlace::Header => {
            let (lead, tail) = match shown {
                Expiry::Kept(_) => (shown.chip(), String::new()),
                Expiry::Soon { days, .. } => (
                    ambre_chrome::commands::tr!("Deleted in ", "Supprim\u{e9} dans ").to_owned(),
                    days_left(days, DaysWords::Bare),
                ),
            };
            let class = if soon {
                "ambre-expiry ambre-expiry-soon"
            } else {
                "ambre-expiry"
            };
            view! {
                <span class=class title=title><span class="dot"></span><span class="ambre-expiry-lead">{lead}</span>{tail}</span>
            }
            .into_any()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64) -> Instant<Relayed> {
        Instant::new(ms)
    }

    /// The civil date of a few instants, the leap day included.
    /// The document sheet of a phone states the date and the rule
    /// (`CHROME-481`).
    #[test]
    fn the_sheet_lead_names_the_date_and_the_rule() {
        let month = TimeSpan::<Sec>::new(30 * 24 * 3600);
        // 8 Jan 2027 at noon, far from now and three days ahead of it.
        let on = at(1_799_409_600_000);
        assert_eq!(
            expiry(on, Instant::<UnixMs>::new(1_797_000_000_000)).sheet_lead(month),
            "Kept until 8\u{a0}Jan\u{a0}2027: this instance deletes a document 30 days after its creation."
        );
        assert_eq!(
            expiry(on, Instant::<UnixMs>::new(1_799_150_400_000)).sheet_lead(month),
            "Deleted on 8\u{a0}Jan\u{a0}2027: this instance deletes a document 30 days after its creation."
        );
    }

    #[test]
    fn a_date_reads_the_utc_day_of_an_instant() {
        assert_eq!(Date::of(at(0)).long(), "1\u{a0}Jan\u{a0}1970");
        // 2026-12-03T10:00:00Z.
        assert_eq!(
            Date::of(at(1_796_292_000_000)).long(),
            "3\u{a0}Dec\u{a0}2026"
        );
        // 2028-02-29T00:00:00Z.
        assert_eq!(Date::of(at(1_835_395_200_000)).short(), "29\u{a0}Feb");
    }

    /// `CHROME-488`: outside the window a chip gives the date;
    /// inside it, the days left rounded up, never fewer than one.
    #[test]
    fn an_expiry_counts_the_days_inside_the_warning_window_alone() {
        let now = Instant::<UnixMs>::new(1_796_292_000_000);
        let day = DAY.get();
        let far = at(now.get() + 8 * day);
        assert!(matches!(expiry(far, now), Expiry::Kept(_)));
        assert_eq!(expiry(far, now).chip(), "Kept until 11\u{a0}Dec");
        let soon = at(now.get() + 2 * day + 1);
        assert_eq!(expiry(soon, now).chip(), "Deleted in 3 days");
        assert!(expiry(soon, now).is_soon());
        assert_eq!(expiry(at(now.get() - 5), now).chip(), "Deleted in 1 day");
        assert_eq!(
            expiry(at(now.get() + 7 * day), now).chip(),
            "Deleted in 7 days"
        );
        let Expiry::Soon { days, .. } = expiry(soon, now) else {
            panic!("inside the window");
        };
        assert_eq!(days_left(days, DaysWords::Bare), "3 days");
        let month = Some(TimeSpan::<Sec>::new(30 * 24 * 3600));
        assert_eq!(
            expiry(soon, now).tooltip(month),
            "Deleted on 5\u{a0}Dec\u{a0}2026: this instance deletes a document 30 days after its creation. Export it to keep a copy."
        );
        assert_eq!(
            expiry(far, now).tooltip(month),
            "This instance deletes a document 30 days after its creation."
        );
    }

    /// `CHROME-484`, `CHROME-531`: the space reads in decimal units, and
    /// once the cap is reached the way out replaces the space left.
    #[test]
    fn the_space_reads_used_cap_and_left() {
        let room = StorageUse {
            cap: Count::<Octets>::new(200_000_000),
            stored: Count::<Octets>::new(38_000_000),
        };
        assert_eq!(used_line(room), "38\u{a0}MB of 200\u{a0}MB");
        assert_eq!(left_line(room), "162\u{a0}MB left.");
        assert_eq!(percent(room), 19);
        let full = StorageUse {
            cap: room.cap,
            stored: Count::<Octets>::new(201_000_000),
        };
        assert_eq!(left_line(full), "Delete a document you own to free space.");
        assert_eq!(percent(full), 100);
        assert_eq!(size(Count::<Octets>::new(1)), "1\u{a0}KB");
        assert_eq!(size(Count::<Octets>::new(1_250_000_000)), "1.3\u{a0}GB");
    }

    /// `CHROME-532`: the rule names the days of the retention.
    #[test]
    fn the_rule_names_the_days_of_the_retention() {
        assert_eq!(
            rule_sentence(TimeSpan::<Sec>::new(30 * 24 * 3600)),
            "This instance deletes a document 30 days after its creation."
        );
    }
}
