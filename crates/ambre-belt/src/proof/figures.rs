//! A figure is read from the window of what the probe posted, then judged
//! against its threshold. The table prints each with its verdict.

use serde_json::Value;

use crate::proof::threshold;

/// What a figure says against its threshold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The figure holds its threshold.
    Pass,
    /// The figure misses its threshold, or no figure was read.
    Fail,
    /// A figure with no threshold, printed for the reader.
    Read,
}

impl Verdict {
    fn of(holds: bool) -> Self {
        if holds { Self::Pass } else { Self::Fail }
    }

    fn word(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Fail => "FAIL",
            Self::Read => "--",
        }
    }
}

/// One line of the result: a figure, its threshold and its verdict.
#[derive(Clone, Debug, PartialEq)]
pub struct Figure {
    pub name: String,
    pub value: String,
    pub threshold: String,
    pub verdict: Verdict,
}

impl Figure {
    fn new(name: &str, value: String, threshold: &str, verdict: Verdict) -> Self {
        Self {
            name: name.to_owned(),
            value,
            threshold: threshold.to_owned(),
            verdict,
        }
    }

    fn read(name: &str, value: String) -> Self {
        Self::new(name, value, "--", Verdict::Read)
    }
}

/// The value at the quantile `q` of `sorted`, by the nearest rank.
pub fn percentile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let rank = ((sorted.len() as f64 - 1.0) * q).round() as usize;
    sorted.get(rank).copied().unwrap_or(f64::NAN)
}

/// The reports of one phase, from its first to its last, both included.
pub struct Window<'a> {
    pub reports: &'a [Value],
}

impl Window<'_> {
    fn first(&self) -> &Value {
        self.reports.first().unwrap_or(&Value::Null)
    }

    fn last(&self) -> &Value {
        self.reports.last().unwrap_or(&Value::Null)
    }

    /// The seconds between the first report and the last, on the clock of the page.
    pub fn seconds(&self) -> f64 {
        let at = |r: &Value| r["at"].as_f64().unwrap_or(0.0);
        (at(self.last()) - at(self.first())) / 1000.0
    }

    /// The paint measures of the phase. The first report closes the time before the phase.
    pub fn paints(&self) -> Vec<f64> {
        let mut paints: Vec<f64> = self
            .reports
            .iter()
            .skip(1)
            .flat_map(|r| r["paints"].as_array().cloned().unwrap_or_default())
            .filter_map(|v| v.as_f64())
            .collect();
        paints.sort_by(f64::total_cmp);
        paints
    }

    /// The seals of the phase that the Sync worker finished, and the time of each, in ms.
    pub fn seals(&self) -> (u64, u64, Vec<f64>) {
        let rest = self.reports.iter().skip(1);
        let sum = |field: &str| -> u64 {
            rest.clone()
                .map(|r| r["seals"][field].as_u64().unwrap_or(0))
                .sum()
        };
        let mut ms: Vec<f64> = rest
            .clone()
            .flat_map(|r| r["seals"]["ms"].as_array().cloned().unwrap_or_default())
            .filter_map(|v| v.as_f64())
            .collect();
        ms.sort_by(f64::total_cmp);
        (sum("done"), sum("failed"), ms)
    }
}

/// The figures of the call worker over `window`. They are the chunk rate, the 99th percentile
/// of the time it holds one chunk, and the share of the wall clock it holds any.
pub fn chunk_figures(window: &Window<'_>) -> Vec<Figure> {
    let (first, last) = (&window.first()["worker"], &window.last()["worker"]);
    if !first.is_object() || !last.is_object() {
        return vec![Figure::new(
            "call worker",
            "no report from the call worker".to_owned(),
            "a report",
            Verdict::Fail,
        )];
    }
    let bin = last["bin"].as_f64().unwrap_or(0.05);
    let counts = |w: &Value| -> Vec<u64> {
        w["hist"]
            .as_array()
            .map(|h| h.iter().map(|v| v.as_u64().unwrap_or(0)).collect())
            .unwrap_or_default()
    };
    let (before, after) = (counts(first), counts(last));
    let hist: Vec<u64> = after
        .iter()
        .enumerate()
        .map(|(i, n)| n.saturating_sub(before.get(i).copied().unwrap_or(0)))
        .collect();
    let over = last["over"]
        .as_u64()
        .unwrap_or(0)
        .saturating_sub(first["over"].as_u64().unwrap_or(0));
    let total: u64 = hist.iter().sum::<u64>() + over;
    let elapsed = last["at"].as_f64().unwrap_or(0.0) - first["at"].as_f64().unwrap_or(0.0);
    let held = last["held"].as_f64().unwrap_or(0.0) - first["held"].as_f64().unwrap_or(0.0);
    if total == 0 || elapsed <= 0.0 {
        return vec![Figure::new(
            "call worker",
            "no chunk held in the phase".to_owned(),
            "a chunk",
            Verdict::Fail,
        )];
    }
    // The bin that holds the 99th percentile: bin `k` holds the spans in [k * bin, (k + 1) * bin).
    let rank = (total as f64 * 0.99).ceil() as u64;
    let mut seen = 0;
    let p99_bin = hist.iter().position(|n| {
        seen += n;
        seen >= rank
    });
    let limit = (threshold::CHUNK_P99_MS / bin).round() as usize;
    let (p99, p99_holds) = match p99_bin {
        Some(k) => (format!("below {:.2} ms", (k + 1) as f64 * bin), k < limit),
        None => (
            format!("at {:.0} ms or more", hist.len() as f64 * bin),
            false,
        ),
    };
    let share = held / elapsed;
    let kinds = last["counts"]
        .as_object()
        .map(|counts| {
            counts
                .iter()
                .map(|(kind, n)| {
                    let was = first["counts"][kind].as_u64().unwrap_or(0);
                    let rate =
                        n.as_u64().unwrap_or(0).saturating_sub(was) as f64 / elapsed * 1000.0;
                    format!("{kind} {rate:.0}/s")
                })
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    vec![
        Figure::read(
            "chunks per second",
            format!("{:.0} ({kinds})", total as f64 / elapsed * 1000.0),
        ),
        Figure::new("one chunk held, p99", p99, "< 5 ms", Verdict::of(p99_holds)),
        Figure::new(
            "call worker held, share of one core",
            format!("{:.1} %", share * 100.0),
            "< 25 %",
            Verdict::of(share < threshold::WORKER_SHARE),
        ),
    ]
}

/// The figures of the paints of the videos over `window`: their rate, and the UI-thread time
/// of one paint.
pub fn paint_figures(window: &Window<'_>) -> Vec<Figure> {
    let paints = window.paints();
    let seconds = window.seconds();
    if paints.is_empty() || seconds <= 0.0 {
        return vec![Figure::new(
            "video paints",
            "no paint of a video".to_owned(),
            "a paint",
            Verdict::Fail,
        )];
    }
    let rate = paints.len() as f64 / seconds;
    let p95 = percentile(&paints, 0.95);
    vec![
        Figure::new(
            "video paints per second",
            format!("{rate:.1}"),
            ">= 30",
            Verdict::of(rate >= threshold::CANVAS_FPS),
        ),
        Figure::new(
            "UI thread per paint, p95",
            format!("{p95:.2} ms"),
            "< 4 ms",
            Verdict::of(p95 < threshold::PAINT_P95_MS),
        ),
        Figure::read(
            "UI thread per paint, median and max",
            format!(
                "{:.2} ms, {:.2} ms, over {} paints",
                percentile(&paints, 0.5),
                percentile(&paints, 1.0),
                paints.len()
            ),
        ),
    ]
}

/// Which sizes the videos of a phase must hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sizes {
    /// One video at the top size and the others at the lowest: the decode proof.
    OneTopEightLow,
    /// The sizes are printed, and hold nothing.
    Printed,
}

/// The figures of the received videos over `window`: how many decode, at what rate each, and
/// at which size.
pub fn video_figures(window: &Window<'_>, floor: f64, sizes: Sizes) -> Vec<Figure> {
    let (first, last) = (window.first(), window.last());
    let seconds = window.seconds();
    let videos = last["videosIn"].as_array().cloned().unwrap_or_default();
    let mut rows: Vec<(f64, u64, f64)> = videos
        .iter()
        .filter_map(|v| {
            let id = v["id"].as_str()?;
            let was = first["videosIn"]
                .as_array()
                .and_then(|a| a.iter().find(|b| b["id"].as_str() == Some(id)))
                .cloned()
                .unwrap_or(Value::Null);
            let delta = |f: &str| v[f].as_f64().unwrap_or(0.0) - was[f].as_f64().unwrap_or(0.0);
            let decoded = delta("decoded");
            (decoded > 0.0).then(|| {
                (
                    decoded / seconds.max(1e-9),
                    v["width"].as_u64().unwrap_or(0),
                    delta("frozen").max(0.0),
                )
            })
        })
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    let slowest = rows.first().map_or(0.0, |r| r.0);
    let top = rows.iter().filter(|r| r.1 == threshold::TOP_WIDTH).count();
    let low = rows.iter().filter(|r| r.1 == threshold::LOW_WIDTH).count();
    let widths: Vec<String> = rows.iter().map(|r| r.1.to_string()).collect();
    let frozen: f64 = rows.iter().map(|r| r.2).sum();
    let size_value = format!("{top} at 1280, {low} at 320 (widths {})", widths.join(" "));
    let size_figure = match sizes {
        Sizes::OneTopEightLow => Figure::new(
            "video sizes",
            size_value,
            "1 at 1280, 8 at 320",
            Verdict::of(top == 1 && low == threshold::VIDEOS - 1),
        ),
        Sizes::Printed => Figure::read("video sizes", size_value),
    };
    vec![
        Figure::new(
            "videos decoding",
            rows.len().to_string(),
            ">= 9",
            Verdict::of(rows.len() >= threshold::VIDEOS),
        ),
        Figure::new(
            "slowest video, decoded per second",
            format!("{slowest:.2}"),
            &format!(">= {floor:.0}"),
            Verdict::of(!rows.is_empty() && slowest >= floor),
        ),
        size_figure,
        Figure::read("freezes of all videos", format!("{frozen:.1} s")),
    ]
}

/// The figures of the file seals of the Sync worker over `window`, which the worker phase
/// needs while it measures.
pub fn seal_figures(window: &Window<'_>) -> Vec<Figure> {
    let (done, failed, ms) = window.seals();
    let busy: f64 = ms.iter().sum::<f64>() / 1000.0;
    let seconds = window.seconds();
    vec![Figure::new(
        "files the Sync worker sealed",
        format!(
            "{done}, {failed} failed, median {:.0} ms, busy {:.0} % of the phase",
            percentile(&ms, 0.5),
            busy / seconds.max(1e-9) * 100.0
        ),
        ">= 1, none failed",
        Verdict::of(done >= 1 && failed == 0),
    )]
}

/// The figure of the echo cancellation of the microphone, as its track reports it.
pub fn echo_figure(last: &Value) -> Figure {
    let echo = last["echo"].as_array().cloned().unwrap_or_default();
    let on = !echo.is_empty() && echo.iter().all(|e| e.as_bool() == Some(true));
    Figure::new(
        "echo cancellation of the microphone",
        Value::Array(echo).to_string(),
        "true",
        Verdict::of(on),
    )
}

/// The figures as a table a terminal prints.
pub fn table(figures: &[Figure]) -> String {
    let width = |f: fn(&Figure) -> &str| figures.iter().map(|x| f(x).len()).max().unwrap_or(0);
    let (a, b, c) = (
        width(|f| &f.name),
        width(|f| &f.value),
        width(|f| &f.threshold),
    );
    figures
        .iter()
        .map(|f| {
            format!(
                "  {:a$}  {:b$}  {:c$}  {}",
                f.name,
                f.value,
                f.threshold,
                f.verdict.word()
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The day `seconds` after the epoch falls on, as `YYYY-MM-DD` in UTC.
pub fn date(seconds: u64) -> String {
    // The civil date of a day count, after Howard Hinnant's `civil_from_days`.
    let z = (seconds / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}
