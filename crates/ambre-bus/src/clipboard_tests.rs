use super::ClipboardBlob;

fn blob(text: &str, ambre: u8) -> ClipboardBlob {
    ClipboardBlob {
        text: text.into(),
        ambre: Some(ambre_core::Payload::new(vec![ambre])),
        ..ClipboardBlob::default()
    }
}

/// A blob and a copied selection print the length of their text alone.
#[test]
fn a_copied_text_prints_its_length_alone() {
    let secret = "Q3 layoffs";
    let mut copied = blob(secret, 1);
    copied.html = Some(secret.to_owned());
    let printed = [
        format!("{copied:?}"),
        format!("{:?}", super::CopyOutcome::Text(secret.to_owned())),
    ];
    for line in printed {
        assert!(line.contains("10 chars"), "{line}");
        assert!(!line.contains(secret), "{line}");
    }
}

/// `UI-THREAD-007`: an empty token is no token, so an empty read or an
/// empty comment never stands for this tab's copy.
#[test]
fn an_empty_token_never_matches() {
    assert_eq!(super::ClipToken::new(String::new()), None);
    assert_eq!(
        ClipboardBlob::html_token("<!--ambre-token:--><b>x</b>"),
        None
    );
    assert_ne!(super::ClipToken::draw([0; 16]).as_str(), "");
}

/// `UI-THREAD-057`: the token survives in the HTML as Firefox 156 hands it
/// back, the comment moved before the `<html>` wrapper it adds.
#[test]
fn the_token_reads_back_from_the_marked_html() {
    let tok = super::ClipToken::new("TOK".to_owned()).unwrap();
    let marked = ClipboardBlob::mark_html("<b>x</b>", &tok);
    assert_eq!(ClipboardBlob::html_token(&marked), Some(tok.clone()));
    let moved = "<!--ambre-token:TOK-->\n<html><head></head><body><b>x</b></body></html>";
    assert_eq!(ClipboardBlob::html_token(moved), Some(tok));
    assert_eq!(ClipboardBlob::html_token("<b>x</b>"), None);
    assert_eq!(ClipboardBlob::html_token("<!--ambre-token:TOK"), None);
}

/// `UI-THREAD-053`: one choice between the kept copy and the read, shared
/// by every view, and decided by the token alone (`UI-THREAD-007`).
#[test]
fn a_paste_takes_the_kept_copy_only_on_the_token() {
    let kept = blob("a\tb", 1);
    let same_text = blob("a\tb", 2);
    // The token says the clipboard is ours.
    assert_eq!(
        ClipboardBlob::source(Some(&kept), &same_text, super::PasteSource::Own),
        &kept
    );
    // No token: the same text from another tab is another copy.
    assert_eq!(
        ClipboardBlob::source(Some(&kept), &same_text, super::PasteSource::Foreign),
        &same_text
    );
    // Nothing was kept.
    assert_eq!(
        ClipboardBlob::source(None, &same_text, super::PasteSource::Own),
        &same_text
    );
    // A plain paste never takes the kept copy.
    let plain = ClipboardBlob {
        form: ambre_core::PasteForm::Plain,
        ..blob("a\tb", 5)
    };
    assert_eq!(
        ClipboardBlob::source(Some(&kept), &plain, super::PasteSource::Own),
        &plain
    );
}

/// Every `.rs` file under `dir`, at any depth.
fn rust_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for path in entries.flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// `UI-THREAD-043`: no source but the launcher's clipboard module spells a
/// clipboard type, so no application can declare one of its own.
#[test]
fn only_the_launcher_names_a_clipboard_type() {
    // A private type is an `x-` type or a `web ` one. Comments may name
    // them; code may not. The needles are built from pieces, so this file
    // does not match its own scan.
    let needles = [concat!("/", "x-"), concat!("\"web", " ")];
    let spells = |source: String| {
        source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .any(|line| needles.iter().any(|n| line.contains(n)))
    };
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    // The launcher's clipboard module, and the tests of the launcher that
    // read the types it wrote.
    let owners = [
        std::path::Path::new("ambre-app/src/host/clipboard.rs"),
        std::path::Path::new("ambre-app/src/host/tests.rs"),
    ];
    // The browser belt reads the types the page wrote; it declares none.
    let belt = crates.join("ambre-belt");
    let mut files = Vec::new();
    rust_files(&crates, &mut files);
    assert!(files.len() > 100, "the scan reads the workspace");
    let offenders: Vec<_> = files
        .iter()
        .filter(|path| !owners.iter().any(|o| path.ends_with(o)) && !path.starts_with(&belt))
        .filter(|path| std::fs::read_to_string(path).is_ok_and(spells))
        .collect();
    assert!(
        offenders.is_empty(),
        "clipboard types named in {offenders:?}"
    );
}

/// `UI-THREAD-087`: an answer settles the copy that asked for it alone. The
/// answer to an earlier copy changes nothing, and a lost answer does not hold
/// the next copy back.
#[test]
fn an_answer_settles_the_last_copy_alone() {
    let mut copies = super::KeptCopy::default();
    let ask = |copies: &mut super::KeptCopy| {
        let ticket = copies.ticket();
        copies.asked(ticket);
        ticket
    };
    let first = ask(&mut copies);
    let second = ask(&mut copies);
    copies.answered(first, blob("first", 1));
    assert_eq!(copies.publish(), None, "the second copy is still under way");
    assert_eq!(copies.kept(), None);
    copies.answered(second, blob("second", 2));
    assert_eq!(copies.publish(), Some(blob("second", 2)));
    assert_eq!(copies.publish(), None, "published once");

    let _lost = ask(&mut copies);
    let third = ask(&mut copies);
    copies.answered(third, blob("third", 3));
    assert_eq!(copies.kept(), Some(&blob("third", 3)));
}

/// `UI-THREAD-088`: the second answer of one copy says that it completes the
/// first. The answer of the next copy is a first one again, and so is the last
/// of two answers that no publish parted.
#[test]
fn a_second_answer_says_it_completes_the_first() {
    let mut copies = super::KeptCopy::default();
    let mut turns = Vec::new();
    for published_between in [true, false] {
        let ticket = copies.ticket();
        copies.asked(ticket);
        for n in [1, 2] {
            copies.answered(ticket, blob("picture", n));
            if n == 2 || published_between {
                assert!(copies.publish().is_some());
                turns.push(copies.turn());
            }
        }
    }
    use super::CopyTurn::{Completed, First};
    assert_eq!(turns, [First, Completed, First]);
}
