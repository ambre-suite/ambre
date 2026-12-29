use super::*;

use ambre_core::id::{Connector, Element, Frame, Id, Thread, User};
use ambre_core::index::Len;
use ambre_core::{Authored, Instant, Payload};
use ambre_core::{
    Bounded, FontSize, Px, Rgba, Slant, StoredBoard, Strikethrough, Underline, Validated,
};
use kurbo::{BezPath, Point, Rect, Size};

/// A rectangle is born with the corner of the mockup, while a note, an
/// ellipse and a decoded fallback keep square corners (`TOILE-UI-439`).
#[test]
fn a_rectangle_is_born_with_rounded_corners() {
    let corner = |kind| ElementStyle::for_kind(kind).corner;
    assert_eq!(corner(ElementKind::Shape(ShapeKind::Rect)), SHAPE_CORNER);
    assert_eq!(SHAPE_CORNER, Px::<StoredBoard>::new(10.0));
    assert_eq!(corner(ElementKind::Sticky), Px::<StoredBoard>::ZERO);
    assert_eq!(
        corner(ElementKind::Shape(ShapeKind::Ellipse)),
        Px::<StoredBoard>::ZERO
    );
    assert_eq!(ElementStyle::default().corner, Px::<StoredBoard>::ZERO);
}

/// A minted id spells its peer and its counter in fixed-width hex, as the
/// board stores it. An id written before the counter was typed reads the
/// same.
#[test]
fn a_minted_id_spells_its_peer_and_counter_in_hex() {
    let peer = ambre_core::PeerId::new(0x1f);
    let counter = IdCounter::new(0x2a);
    assert_eq!(
        Id::<Element>::mint_from(peer, counter).as_str(),
        "000000000000001f_0000002a"
    );
    assert_eq!(
        Id::<Connector>::mint_from(peer, IdCounter::new(0x2b)).as_str(),
        "000000000000001f_0000002b"
    );
}

/// A binary clipboard field encodes as the bare bytes a `Vec<u8>` did.
/// A payload already on the clipboard reads back, and `Debug` prints the
/// length alone. The JSON form is the role-blind one
/// `ambre_core::payload` proves.
#[test]
fn a_binary_clipboard_field_keeps_the_bytes_of_a_vec() {
    let bytes = vec![0xde, 0xad, 0x00, 0x01];
    let field = ClipValue::Bin(Payload::<ClipBytes>::new(bytes.clone()));
    let encoded = postcard::to_allocvec(&field).expect("a field encodes");
    let mut expected = vec![3];
    expected.extend(postcard::to_allocvec(&bytes).expect("a vec encodes"));
    assert_eq!(encoded, expected, "variant index 3, then the bare bytes");
    assert_eq!(postcard::from_bytes::<ClipValue>(&encoded), Ok(field));
    let clip = Payload::<ClipBytes>::new(bytes.clone());
    assert_eq!(format!("{clip:?}"), "ClipBytes(4 bytes)");
}

/// Every board type and command that holds a text a user typed prints its
/// length in `Debug`, and none of the text.
#[test]
fn a_typed_text_prints_its_length_alone() {
    let id = Id::<Element>::mint_from(ambre_core::PeerId::new(1), IdCounter::new(2));
    let frame_id = Id::<Frame>::mint_from(ambre_core::PeerId::new(1), IdCounter::new(5));
    let thread = Id::<Thread>::mint_from(ambre_core::PeerId::new(1), IdCounter::new(6));
    let secret = "Q3 layoffs".to_owned();
    let delta = TextDelta {
        insert: secret.clone(),
        ..TextDelta::default()
    };
    let address = Validated::<WebAddress>::parse("https://a.example").expect("an address");
    let ts = Instant::<Authored>::default();
    let message = CommentMessage {
        author: Id::<User>::mint(),
        by: WrittenBy::Me,
        ts,
        edited: None,
        body: secret.clone(),
    };
    let summary = CommentSummary {
        id: thread.clone(),
        anchor: CommentAnchor::Element(id.clone()),
        resolved: ambre_core::ThreadState::default(),
        messages: Len::<ThreadMessage>::new(1),
        preview: secret.clone(),
    };
    let frame = DeckFrame {
        id: frame_id.clone(),
        name: secret.clone(),
        items: ambre_core::Count::<Elements>::new(0),
    };
    // A copied frame carries its notes, and a copied sticky its body.
    let payload = ClipboardPayload {
        elements: vec![ClipElement {
            fields: vec![(ElementKey::Body, ClipValue::Str(secret.clone()))],
            notes: Some(secret.clone()),
            chart: None,
        }],
        connectors: Vec::new(),
        membership: Vec::new(),
        origin: Rect::ZERO,
        pictures: Vec::new(),
    };
    let commands = [
        ToileCommand::SetText {
            id: id.clone(),
            base: secret.clone().into(),
            text: secret.clone().into(),
        },
        ToileCommand::RenameFrame {
            frame: id.clone(),
            name: secret.clone(),
        },
        ToileCommand::EditNotes {
            frame: frame_id.clone(),
            base: secret.clone(),
            delta: delta.clone(),
        },
        ToileCommand::CreateComment {
            anchor: CommentAnchor::Element(id.clone()),
            body: secret.clone(),
            ts,
        },
        ToileCommand::ReplyComment {
            thread: thread.clone(),
            body: secret.clone(),
            ts,
        },
        ToileCommand::SetConnectorLabel {
            id: Id::<Connector>::mint_from(ambre_core::PeerId::new(1), IdCounter::new(3)),
            base: secret.clone(),
            text: secret.clone(),
        },
        ToileCommand::CreateElement {
            kind: ElementKind::Sticky,
            at: Point::ZERO,
            size: Size::ZERO,
            content: InitContent::Text(secret.clone().into()),
            fill: None,
            correlate: None,
        },
        ToileCommand::PasteElements {
            payload: payload.clone(),
            at: Point::ZERO,
        },
    ];
    let printed = [
        format!("{delta:?}"),
        format!("{message:?}"),
        format!("{summary:?}"),
        format!("{frame:?}"),
        format!("{:?}", InitContent::Text(secret.clone().into())),
        format!("{:?}", ToileEvent::Clipboard(None, payload)),
        format!(
            "{:?}",
            ToileEvent::SlideChanged(Box::new(SlideChange {
                notes: secret.clone(),
                ..SlideChange::default()
            }))
        ),
        format!(
            "{:?}",
            ToileEvent::NotesChanged {
                frame: frame_id.clone(),
                notes: secret.clone(),
            }
        ),
        format!("{:?}", DisplayGeom::Sticky(secret.clone().into())),
        format!("{:?}", DisplayGeom::Text(secret.clone().into())),
        format!("{:?}", DisplayGeom::Frame(secret.clone())),
        format!(
            "{:?}",
            DisplayConnector {
                id: Id::<Connector>::mint_from(ambre_core::PeerId::new(1), IdCounter::new(4)),
                path: BezPath::new(),
                path_type: Default::default(),
                style: ElementStyle::default(),
                arrows: EndCaps {
                    start: Cap::Plain,
                    end: Cap::Arrow,
                },
                label: secret.clone(),
            }
        ),
    ]
    .into_iter()
    .chain(commands.iter().map(|command| format!("{command:?}")));
    for line in printed {
        assert!(line.contains("10 chars"), "{line}");
        assert!(!line.contains("Q3 layoffs"), "{line}");
    }
    assert_eq!(format!("{address:?}"), "17 chars");
    // A failure names its kind and quotes no text (`INTEROP-004`).
    let failed = ToileEvent::Interop(ambre_bus::interop::InteropAnswer::failed(
        ambre_bus::interop::Direction::Import,
        ambre_bus::interop::InteropError::Stopped(ambre_core::StopCause::PastBound),
    ));
    assert!(format!("{failed:?}").contains("Stopped(PastBound)"));
    assert_eq!(format!("{:?}", ToileError::WriteFailed), "WriteFailed");
    assert_eq!(format!("{:?}", ToileCommand::Undo), "Undo");
}

/// A stroke sample keeps the twelve bytes of three bare `f32`s, and a
/// stored one pressed harder than full does not decode.
#[test]
fn a_stroke_sample_keeps_three_floats_and_refuses_a_pressure_past_one() {
    let sample = StrokePoint {
        x: Px::<StoredBoard>::new(1.5),
        y: Px::<StoredBoard>::new(-2.0),
        pressure: Bounded::<UnitFraction>::HALF,
    };
    let encoded = postcard::to_allocvec(&sample).expect("a sample encodes");
    let bare = postcard::to_allocvec(&(1.5_f32, -2.0_f32, 0.5_f32)).expect("floats encode");
    assert_eq!(encoded, bare);
    assert_eq!(postcard::from_bytes::<StrokePoint>(&encoded), Ok(sample));
    for pressure in [2.0_f32, -0.5, f32::NAN] {
        let stored = postcard::to_allocvec(&(1.5_f32, -2.0_f32, pressure)).expect("encodes");
        assert!(
            postcard::from_bytes::<StrokePoint>(&stored).is_err(),
            "pressure {pressure} is refused"
        );
    }
}

/// A copied element's field keys encode as the words the board stores,
/// the bytes a `String` key gave. A key no schema names is skipped as the
/// bytes are read, and the fields beside it are kept.
#[test]
fn a_clipboard_key_travels_as_its_word_and_an_unknown_one_is_skipped() {
    let element = ClipElement {
        fields: vec![(ElementKey::X, ClipValue::F64(1.5))],
        notes: None,
        chart: None,
    };
    let as_words = (
        vec![("x".to_owned(), ClipValue::F64(1.5))],
        None::<String>,
        None::<crate::message::ChartContent>,
    );
    let bytes = postcard::to_allocvec(&element).expect("an element encodes");
    assert_eq!(
        bytes,
        postcard::to_allocvec(&as_words).expect("words encode")
    );

    let stray = (
        vec![
            ("stray".to_owned(), ClipValue::Bool(true)),
            ("x".to_owned(), ClipValue::F64(1.5)),
        ],
        None::<String>,
        None::<crate::message::ChartContent>,
    );
    let bytes = postcard::to_allocvec(&stray).expect("words encode");
    assert_eq!(postcard::from_bytes::<ClipElement>(&bytes), Ok(element));
}

/// `TOILE-267`: an address that crosses a channel is parsed again on the
/// far side. A safe one keeps its bytes, and an unsafe one never decodes.
#[test]
fn a_received_address_is_checked_again() {
    let safe = Validated::<WebAddress>::parse("https://example.com/a").expect("a safe address");
    let bytes = postcard::to_allocvec(&safe).expect("encodes");
    assert_eq!(
        postcard::to_allocvec(&"https://example.com/a").expect("encodes"),
        bytes,
        "the wire carries the bare text"
    );
    assert_eq!(
        postcard::from_bytes::<Validated<WebAddress>>(&bytes),
        Ok(safe)
    );
    for hostile in [
        "javascript:alert(1)",
        "data:text/html,x",
        "http://example.com",
    ] {
        let bytes = postcard::to_allocvec(&hostile).expect("encodes");
        assert!(
            postcard::from_bytes::<Validated<WebAddress>>(&bytes).is_err(),
            "{hostile}"
        );
    }
}

/// A sample whose name breaks the display-name rule keeps
/// its cursor, and loses the name alone.
#[test]
fn a_blank_sample_name_decodes_as_no_name() {
    let plain = PresencePayload {
        cursor: Some(Point { x: 1.0, y: 2.0 }),
        ..PresencePayload::default()
    };
    let bytes = postcard::to_allocvec(&plain).unwrap();
    // The name leads the sample: swap its `None` for a blank text.
    let mut forged = postcard::to_allocvec(&Some("   ")).unwrap();
    forged.extend_from_slice(&bytes[1..]);
    let read: PresencePayload = postcard::from_bytes(&forged).unwrap();
    assert_eq!(read, plain);
    let named = PresencePayload {
        name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada").ok(),
        ..plain
    };
    let bytes = postcard::to_allocvec(&named).unwrap();
    assert_eq!(
        postcard::from_bytes::<PresencePayload>(&bytes).unwrap(),
        named
    );
}

/// `TOILE-UI-281`: whatever zoom a producer writes, the culling rectangle
/// stays finite and no larger than the widest zoom-out shows.
#[test]
fn any_zoom_culls_a_finite_rect() {
    let widest = Viewport {
        zoom: MIN_ZOOM,
        ..Viewport::default()
    }
    .to_world_rect();
    for zoom in [
        0.0,
        -1.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        1e-300,
    ] {
        let r = Viewport {
            zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(zoom),
            ..Viewport::default()
        }
        .to_world_rect();
        assert!(
            r.width().is_finite() && r.height().is_finite(),
            "zoom {zoom}"
        );
        assert!(
            r.width() > 0.0 && r.width() <= widest.width(),
            "zoom {zoom}"
        );
    }
}

/// `TOILE-UI-071`: the register carries its layout version, and a style
/// written under the current layout reads back whole.
#[test]
fn a_style_round_trips_through_its_version() {
    let style = ElementStyle {
        fill: Some(Rgba::from_bits(0xaabb_ccff)),
        corner: Px::<StoredBoard>::new(8.0),
        shadow: Some(Shadow {
            color: Rgba::from_bits(0x0000_00ff),
            dx: Px::<StoredBoard>::new(1.0),
            dy: Px::<StoredBoard>::new(2.0),
            blur: Px::<StoredBoard>::new(3.0),
        }),
        font: FontSpec {
            family: Some(FontFamily::Serif),
            size: FontSizeChoice::from_whole_points(Some(24)),
            weight: ambre_core::Bounded::<ambre_core::FontWeight>::new(600).unwrap(),
            italic: Slant::Italic,
            underline: Underline::Plain,
            strikethrough: Strikethrough::Struck,
        },
        ..ElementStyle::default()
    };
    let bytes = style.to_bytes();
    assert_eq!(StyleLayout::from_byte(bytes[0]), Some(StyleLayout::CURRENT));
    assert_eq!(ElementStyle::try_from_bytes(&bytes), Some(style));
}

/// A size choice is stored as the bare points it names, zero for
/// automatic, and a named size is never zero.
#[test]
fn a_size_choice_is_stored_as_its_points() {
    let twelve = FontSizeChoice::from_whole_points(Some(12));
    let bytes = postcard::to_allocvec(&twelve).expect("encodes");
    assert_eq!(bytes, postcard::to_allocvec(&12.0_f32).expect("encodes"));
    assert_eq!(postcard::from_bytes::<FontSizeChoice>(&bytes), Ok(twelve));
    let auto = postcard::to_allocvec(&FontSizeChoice::AUTO).expect("encodes");
    assert_eq!(auto, postcard::to_allocvec(&0.0_f32).expect("encodes"));
    assert_eq!(
        postcard::from_bytes::<FontSizeChoice>(&auto),
        Ok(FontSizeChoice::AUTO)
    );
    let negative = postcard::to_allocvec(&-1.0_f32).expect("encodes");
    assert!(postcard::from_bytes::<FontSizeChoice>(&negative).is_err());
    assert_eq!(FontSizeChoice::fixed(FontSize::from_whole_points(0)), None);
    assert_eq!(
        FontSizeChoice::from_whole_points(Some(0)),
        FontSizeChoice::AUTO
    );
    assert_eq!(
        FontSizeChoice::AUTO.or_default(),
        FontSize::from_whole_points(12)
    );
    assert_eq!(twelve.whole_points(), Some(12));
    assert_eq!(FontSizeChoice::AUTO.whole_points(), None);
}

/// A size a peer stored past the cap reads as the cap, and the style
/// still decodes (`CANVAS-088`).
#[test]
fn a_size_choice_past_the_cap_reads_as_the_cap() {
    let huge = postcard::to_allocvec(&1.0e6_f32).expect("encodes");
    assert_eq!(
        postcard::from_bytes::<FontSizeChoice>(&huge),
        Ok(FontSizeChoice::fixed(TEXT_FONT_SIZE_MAX).expect("a named size"))
    );
    assert_eq!(TEXT_FONT_SIZE_MAX.points(), 4000.0);
    let past = postcard::to_allocvec(&4001.0_f32).expect("encodes");
    let read = postcard::from_bytes::<FontSizeChoice>(&past).expect("decodes");
    assert_eq!(read.whole_points(), Some(4000));
    let in_range = postcard::to_allocvec(&7.5_f32).expect("encodes");
    let read = postcard::from_bytes::<FontSizeChoice>(&in_range).expect("decodes");
    assert_eq!(postcard::to_allocvec(&read).expect("encodes"), in_range);
}

/// `TOILE-UI-071`: a register carrying a layout this build does not know is
/// reported, never silently reset to the default.
#[test]
fn a_style_from_an_unknown_layout_is_reported() {
    let mut bytes = vec![StyleLayout::CURRENT.byte() + 1];
    bytes.extend_from_slice(&postcard::to_allocvec(&ElementStyle::default()).unwrap());
    assert_eq!(ElementStyle::try_from_bytes(&bytes), None);
}

/// An empty register is a style never written, and it reads as the default.
#[test]
fn an_empty_register_reads_as_the_default() {
    assert_eq!(
        ElementStyle::try_from_bytes(&[]),
        Some(ElementStyle::default())
    );
}

/// `TOILE-329`: a style an older build wrote ends at the text colour. It
/// reads as the same style, with no alignment and no place.
#[test]
fn a_style_of_the_first_layout_reads_whole() {
    let style = ElementStyle::for_kind(ElementKind::Sticky);
    let now = style.to_bytes();
    let mut older = now[..now.len() - 2].to_vec();
    older[0] = StyleLayout::V1.byte();
    assert_eq!(ElementStyle::try_from_bytes(&older), Some(style));

    let placed = ElementStyle {
        align: Some(ambre_core::TextAlign::Right),
        place: Some(ambre_core::cell::CellVAlign::Bottom),
        ..ElementStyle::default()
    };
    let bytes = placed.to_bytes();
    assert_eq!(ElementStyle::try_from_bytes(&bytes), Some(placed));
}
