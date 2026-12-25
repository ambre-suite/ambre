use super::*;
use ambre_core::id::{Channel, Id, Message};

const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn channel() -> DraftOf {
    DraftOf::Channel(Id::<Channel>::mint())
}

/// A size reads in the largest unit it reaches once rounded up. So a
/// size just short of a megabyte reads "1.0 MB", never "1024 KB".
#[test]
fn a_size_label_never_reads_1024_kb() {
    assert_eq!(size_label(Count::<Octets>::new(512)), "512 B");
    assert_eq!(size_label(Count::<Octets>::new(1024)), "1 KB");
    assert_eq!(size_label(Count::<Octets>::new(1025)), "2 KB");
    assert_eq!(size_label(Count::<Octets>::new(1023 * 1024)), "1023 KB");
    assert_eq!(size_label(Count::<Octets>::new(1023 * 1024 + 1)), "1.0 MB");
    assert_eq!(size_label(Count::<Octets>::new(1024 * 1024 - 1)), "1.0 MB");
    assert_eq!(size_label(Count::<Octets>::new(3_565_158)), "3.4 MB");
}

fn begin(uploads: &mut Uploads, id: u64, of: DraftOf, name: &str) -> bool {
    uploads.begin(
        Seq::nth(id),
        of,
        name.to_owned(),
        MediaType::new("image/png".to_owned()),
        Count::<Octets>::new(10),
    )
}

/// The debug form of a picked file and of a file still uploading names
/// the length of its name, never a char of it.
#[test]
fn a_file_name_debugs_its_length_alone() {
    let picked = PickedFile {
        name: "secret.pdf".to_owned(),
        media_type: MediaType::new("application/pdf".to_owned()),
        data: Ok(ambre_core::Payload::<ambre_core::MediaBytes>::new(
            b"secret".to_vec(),
        )),
    };
    let shown = format!("{picked:?}");
    assert!(!shown.contains("secret"), "{shown}");
    assert!(shown.contains("name: ByteCount(10)"), "{shown}");
    assert!(shown.contains("MediaBytes(6 bytes)"), "{shown}");
    let mut uploads = Uploads::default();
    assert!(begin(&mut uploads, 1, channel(), "secret.pdf"));
    uploads.restore(channel(), vec![received("secret.txt")]);
    let shown = format!("{uploads:?}");
    assert!(!shown.contains("secret"), "{shown}");
    assert!(shown.contains("name: ByteCount(10)"), "{shown}");
    assert!(shown.contains("ready: 1"), "{shown}");
}

/// The debug form of a failed upload names the length of the file's
/// name, never a char of it.
#[test]
fn a_failed_upload_debugs_its_name_length_alone() {
    let failed = Uploaded::Failed {
        of: channel(),
        name: "secret.pdf".to_owned(),
    };
    let shown = format!("{failed:?}");
    assert!(!shown.contains("secret"), "{shown}");
    assert!(shown.contains("name: ByteCount(10)"), "{shown}");
}

/// A fetched file named `name`.
fn received(name: &str) -> Attachment {
    Attachment {
        media_ref: Validated::<ContentHash>::parse(HASH).expect("an address"),
        name: name.to_owned(),
        media_type: MediaType::new("application/pdf".to_owned()),
        size: Count::<Octets>::new(10),
    }
}

/// `DOCFILE-019`, `DOCFILE-020`: a name another member sent never names a
/// place outside the download folder, and fits the bound. A safe extension
/// stays.
#[test]
fn a_received_name_saves_inside_the_download_folder() {
    let long = format!("{}.pdf", "a".repeat(300));
    let cases = [
        ("../../.ssh/authorized_keys", "authorized_keys"),
        ("..\\..\\boot.ini", "boot.ini"),
        ("..", "attachment"),
        ("a\u{0}b\nc.pdf", "abc.pdf"),
        ("report.pdf", "report.pdf"),
    ];
    for (sent, saved) in cases {
        let name = download_name(&received(sent));
        assert_eq!(name.as_str(), saved, "sent as {sent:?}");
        assert!(ambre_client_core::ExportFilename::new(name.as_str()).is_ok());
    }
    let name = download_name(&received(&long));
    assert!(ambre_client_core::ExportFilename::new(name.as_str()).is_ok());
    assert!(name.as_str().ends_with(".pdf"), "{}", name.as_str());
}

/// `MURMURE-132`: a file joins its draft once the relay answered, and the
/// draft holds while it uploads.
#[test]
fn a_file_joins_its_draft_once_its_upload_is_answered() {
    let mut uploads = Uploads::default();
    let of = channel();
    assert!(begin(&mut uploads, 1, of, "a.png"));
    assert!(uploads.busy(of));
    assert!(uploads.ready(of).is_empty());
    assert_eq!(
        uploads.uploaded(
            Seq::nth(1),
            &Validated::<ContentHash>::parse(HASH).expect("an address")
        ),
        Some(Uploaded::Ready(of))
    );
    assert!(!uploads.busy(of));
    assert_eq!(uploads.ready(of)[0].media_ref.as_str(), HASH);
    assert_eq!(uploads.take(of).len(), 1);
    assert!(uploads.ready(of).is_empty());
}

/// `MURMURE-133`: a failed upload, or an address this build cannot read,
/// adds nothing and names its file.
#[test]
fn a_failed_upload_adds_nothing_and_names_its_file() {
    let mut uploads = Uploads::default();
    let of = channel();
    begin(&mut uploads, 1, of, "a.png");
    begin(&mut uploads, 2, of, "b.png");
    let failed = |name: &str| {
        Some(Uploaded::Failed {
            of,
            name: name.to_owned(),
        })
    };
    assert_eq!(uploads.failed(Seq::nth(1)), failed("a.png"));
    assert_eq!(uploads.failed(Seq::nth(2)), failed("b.png"));
    assert!(!uploads.busy(of));
    assert!(uploads.ready(of).is_empty());
    assert_eq!(uploads.failed(Seq::nth(3)), None);
}

/// A raster image opens; a type that can carry script saves.
#[test]
fn only_a_raster_image_opens_in_a_tab() {
    let opens = |named: &str| opens_as(&MediaType::new(named.to_owned()));
    assert_eq!(opens("image/png"), Some(KnownMediaType::Png));
    assert_eq!(opens(" IMAGE/JPEG "), Some(KnownMediaType::Jpeg));
    for saves in ["image/svg+xml", "text/html", "application/pdf", ""] {
        assert_eq!(opens(saves), None, "{saves} saves");
    }
}

#[test]
fn a_thread_draft_takes_a_file_and_a_blank_name_takes_none() {
    let mut uploads = Uploads::default();
    let thread = DraftOf::Thread(Id::<Channel>::mint(), Id::<Message>::mint());
    assert!(begin(&mut uploads, 1, thread, "a.png"));
    assert!(!begin(&mut uploads, 2, channel(), "  "));
    assert_eq!(uploads.pending.len(), 1);
}
