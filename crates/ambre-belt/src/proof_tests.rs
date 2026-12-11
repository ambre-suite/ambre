use super::*;

/// A report of the probe at `at` ms, with the totals of the call worker `worker`.
fn report(at: f64, worker: Value) -> Value {
    json!({ "at": at, "worker": worker, "paints": [], "videosIn": [] })
}

/// Totals of the call worker: `n` chunks in the bin `bin` of 0.05 ms, `held` ms held.
fn totals(at: f64, bin: usize, n: u64, held: f64) -> Value {
    let mut hist = vec![0u64; 400];
    hist[bin] = n;
    json!({ "bin": 0.05, "hist": hist, "over": 0, "held": held, "at": at,
            "counts": { "send video": n } })
}

fn verdict(figures: &[Figure], name: &str) -> Verdict {
    figures
        .iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("no figure {name} in {figures:?}"))
        .verdict
}

#[test]
fn a_chunk_below_five_ms_at_the_99th_percentile_passes_and_one_at_five_fails() {
    // 1 000 chunks in the bin [4.95, 5.0) over 10 s, held 1 s: a pass on both.
    let reports = [
        report(0.0, totals(0.0, 0, 0, 0.0)),
        report(10_000.0, totals(10_000.0, 99, 1_000, 1_000.0)),
    ];
    let figures = chunk_figures(&Window { reports: &reports });
    assert_eq!(verdict(&figures, "one chunk held, p99"), Verdict::Pass);
    assert_eq!(
        verdict(&figures, "call worker held, share of one core"),
        Verdict::Pass
    );
    assert_eq!(figures[0].value, "100 (send video 100/s)");
    // The bin [5.0, 5.05) is 5 ms, which the budget refuses.
    let reports = [
        report(0.0, totals(0.0, 0, 0, 0.0)),
        report(10_000.0, totals(10_000.0, 100, 1_000, 2_500.0)),
    ];
    let figures = chunk_figures(&Window { reports: &reports });
    assert_eq!(verdict(&figures, "one chunk held, p99"), Verdict::Fail);
    // 2 500 ms held over 10 000 ms is 25 %, which "under 25 %" refuses.
    assert_eq!(
        verdict(&figures, "call worker held, share of one core"),
        Verdict::Fail
    );
}

#[test]
fn the_99th_percentile_reads_the_chunks_of_the_phase_alone() {
    // Before the phase, every chunk was slow; in it, 99 fast and 1 slow.
    let mut before = totals(0.0, 300, 500, 0.0);
    before["over"] = json!(7);
    let mut after = totals(5_000.0, 300, 501, 100.0);
    after["hist"][2] = json!(99);
    after["over"] = json!(7);
    let reports = [report(0.0, before), report(5_000.0, after)];
    let figures = chunk_figures(&Window { reports: &reports });
    assert_eq!(verdict(&figures, "one chunk held, p99"), Verdict::Pass);
    assert_eq!(figures[1].value, "below 0.15 ms");
}

#[test]
fn a_phase_with_no_report_of_the_call_worker_fails() {
    let reports = [report(0.0, Value::Null), report(1_000.0, Value::Null)];
    let figures = chunk_figures(&Window { reports: &reports });
    assert_eq!(figures.len(), 1);
    assert_eq!(figures[0].verdict, Verdict::Fail);
}

#[test]
fn paints_read_their_rate_and_their_95th_percentile() {
    let paints: Vec<f64> = (0..300).map(|i| if i < 290 { 2.0 } else { 9.0 }).collect();
    let reports = [
        json!({ "at": 0.0, "paints": [50.0] }),
        json!({ "at": 5_000.0, "paints": paints }),
    ];
    let figures = paint_figures(&Window { reports: &reports });
    // The paint of 50 ms came before the phase, so it counts for nothing.
    assert_eq!(figures[0].value, "60.0");
    assert_eq!(verdict(&figures, "video paints per second"), Verdict::Pass);
    assert_eq!(verdict(&figures, "UI thread per paint, p95"), Verdict::Pass);
    let slow = [
        json!({ "at": 0.0, "paints": [] }),
        json!({ "at": 10_000.0, "paints": vec![4.0; 290] }),
    ];
    let figures = paint_figures(&Window { reports: &slow });
    assert_eq!(verdict(&figures, "video paints per second"), Verdict::Fail);
    assert_eq!(verdict(&figures, "UI thread per paint, p95"), Verdict::Fail);
}

/// A report with `videos` received: (id, width, decoded frames).
fn videos(at: f64, videos: &[(&str, u64, f64)]) -> Value {
    let list: Vec<Value> = videos
        .iter()
        .map(|(id, width, decoded)| json!({ "id": id, "width": width, "decoded": decoded, "frozen": 0.0 }))
        .collect();
    json!({ "at": at, "videosIn": list })
}

#[test]
fn nine_videos_at_one_top_and_eight_low_pass_the_decode_proof() {
    let ids: Vec<String> = (0..9).map(|i| format!("v{i}")).collect();
    let before: Vec<(&str, u64, f64)> = ids.iter().map(|id| (id.as_str(), 320, 100.0)).collect();
    let mut after: Vec<(&str, u64, f64)> = ids
        .iter()
        .map(|id| (id.as_str(), 320, 100.0 + 1_500.0))
        .collect();
    after[0].1 = 1280;
    let reports = [videos(0.0, &before), videos(60_000.0, &after)];
    let figures = video_figures(&Window { reports: &reports }, 25.0, Sizes::OneTopEightLow);
    assert_eq!(verdict(&figures, "videos decoding"), Verdict::Pass);
    assert_eq!(
        verdict(&figures, "slowest video, decoded per second"),
        Verdict::Pass
    );
    assert_eq!(verdict(&figures, "video sizes"), Verdict::Pass);
    // The same 25 pictures a second fail the canvas floor of 30.
    let figures = video_figures(&Window { reports: &reports }, 30.0, Sizes::Printed);
    assert_eq!(
        verdict(&figures, "slowest video, decoded per second"),
        Verdict::Fail
    );
    assert_eq!(verdict(&figures, "video sizes"), Verdict::Read);
}

#[test]
fn a_video_that_decodes_nothing_in_the_phase_is_not_counted() {
    let before = [("a", 320, 10.0), ("b", 320, 10.0)];
    let after = [("a", 320, 310.0), ("b", 320, 10.0)];
    let reports = [videos(0.0, &before), videos(10_000.0, &after)];
    let figures = video_figures(&Window { reports: &reports }, 25.0, Sizes::OneTopEightLow);
    assert_eq!(figures[0].value, "1");
    assert_eq!(verdict(&figures, "videos decoding"), Verdict::Fail);
    assert_eq!(verdict(&figures, "video sizes"), Verdict::Fail);
}

#[test]
fn the_seals_of_the_phase_count_from_its_second_report() {
    let reports = [
        json!({ "at": 0.0, "seals": { "done": 5, "failed": 1, "ms": [1.0] } }),
        json!({ "at": 2_000.0, "seals": { "done": 1, "failed": 0, "ms": [900.0] } }),
        json!({ "at": 4_000.0, "seals": { "done": 2, "failed": 0, "ms": [800.0, 1_000.0] } }),
    ];
    let window = Window { reports: &reports };
    assert_eq!(window.seals(), (3, 0, vec![800.0, 900.0, 1_000.0]));
    assert_eq!(seal_figures(&window)[0].verdict, Verdict::Pass);
    let idle = [json!({ "at": 0.0 }), json!({ "at": 2_000.0 })];
    assert_eq!(
        seal_figures(&Window { reports: &idle })[0].verdict,
        Verdict::Fail
    );
}

#[test]
fn echo_cancellation_passes_only_when_every_microphone_reports_it() {
    assert_eq!(
        echo_figure(&json!({ "echo": [true] })).verdict,
        Verdict::Pass
    );
    assert_eq!(
        echo_figure(&json!({ "echo": [true, false] })).verdict,
        Verdict::Fail
    );
    assert_eq!(echo_figure(&json!({ "echo": [] })).verdict, Verdict::Fail);
}

#[test]
fn a_date_reads_as_its_civil_day() {
    assert_eq!(date(0), "1970-01-01");
    assert_eq!(date(951_782_400), "2000-02-29");
    assert_eq!(date(1_794_528_000), "2026-11-13");
}

#[test]
fn the_probe_is_the_first_script_of_the_head() {
    let page = "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\" />";
    let injected = inject(page);
    assert!(
        injected.starts_with(
            "<!DOCTYPE html>\n<html lang=\"en\">\n<head><script src=\"/proof/probe.js\"></script>\n"
        ),
        "{injected}"
    );
}

#[test]
fn a_plan_names_what_a_phone_lacks() {
    let vars = |pairs: &'static [(&'static str, &'static str)]| {
        move |name: &str| {
            pairs
                .iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| (*v).to_owned())
        }
    };
    let missing = Plan::read(vars(&[])).unwrap_err();
    assert!(missing.starts_with("PROOF_HOST"), "{missing}");
    let no_cert = Plan::read(vars(&[("PROOF_HOST", "192.168.1.20")])).unwrap_err();
    assert!(no_cert.starts_with("PROOF_CERT"), "{no_cert}");
    let phone = Plan::read(vars(&[
        ("PROOF_HOST", "192.168.1.20"),
        ("PROOF_CERT", "c.pem"),
        ("PROOF_KEY", "k.pem"),
        ("PROOF_DECODE_MINUTES", "30"),
    ]))
    .unwrap();
    assert_eq!(phone.port, 8443);
    assert_eq!(phone.senders, 9);
    assert_eq!(phone.decode, Duration::from_secs(1_800));
    assert_eq!(phone.scheme(), "https");
    let desktop = Plan::read(vars(&[
        ("PROOF_RECEIVER", "desktop"),
        ("PROOF_SENDERS", "3"),
    ]))
    .unwrap();
    assert_eq!(desktop.host, IpAddr::from(std::net::Ipv4Addr::LOCALHOST));
    assert_eq!((desktop.port, desktop.videos()), (0, 3));
    assert_eq!(desktop.scheme(), "http");
    let bad = Plan::read(vars(&[("PROOF_RECEIVER", "tablet")])).unwrap_err();
    assert!(bad.starts_with("PROOF_RECEIVER"), "{bad}");
}

#[test]
fn the_seal_answer_prefix_is_a_prefix_of_a_real_answer() {
    use ambre_bus::{LogicEvent, RestEvent};
    let messages = seal_messages();
    let prefix: Vec<u8> = serde_json::from_value(messages["sealed"].clone()).unwrap();
    let id: ambre_core::Seq<ambre_bus::Request> =
        postcard::from_bytes(&postcard::to_allocvec(&SEAL_ID).unwrap()).unwrap();
    let real = postcard::to_allocvec(&LogicEvent::Rest {
        id: Some(id),
        evt: RestEvent::DocFileSealed {
            data: ambre_core::Payload::new(vec![7; 70_000]),
        },
    })
    .unwrap();
    assert!(real.starts_with(&prefix));
    let failed: Vec<u8> = serde_json::from_value(messages["failed"].clone()).unwrap();
    assert!(!real.starts_with(&failed));
    let command: Vec<u8> = serde_json::from_value(messages["command"].clone()).unwrap();
    let decoded: ambre_bus::SyncCommand = postcard::from_bytes(&command).unwrap();
    assert!(
        matches!(
            decoded,
            ambre_bus::SyncCommand::Rest {
                cmd: ambre_bus::RestCommand::SealDocFile { .. },
                ..
            }
        ),
        "{decoded:?}"
    );
}
