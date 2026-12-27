//! The space document and its catalogue
//! (`features/ambre-spec-murmure-spaces.md`).

use ambre_bus::{Authored, ChannelTopic, Instant, SealedChannelKey};
use ambre_core::Validated;
use ambre_core::id::{Category, Channel, Id, Space};
use loro::{LoroDoc, LoroValue};

use crate::logic::document::schema::{DocumentKind, HeaderKey, read_version};
use crate::{ChannelState, ChannelType, Listing, MurmureError, SCHEMA_VERSION, SpaceState};
use ambre_core::crdt::CrdtName as _;

const NOW: Instant<Authored> = Instant::<Authored>::new(1_700_000_000_000);

fn channel(channel_type: ChannelType, name: &str) -> ChannelState {
    ChannelState::create(
        Id::<Channel>::mint(),
        channel_type,
        Some(&crate::logic::fit_name(name)),
        NOW,
    )
    .expect("create")
}

fn sealed(byte: u8) -> SealedChannelKey {
    SealedChannelKey::from_bytes(vec![byte; 72])
}

fn topic(text: &str) -> Validated<ChannelTopic> {
    Validated::<ChannelTopic>::parse(text).expect("a topic")
}

/// A listing with no topic and no category.
fn listing(key: SealedChannelKey) -> Listing<'static> {
    Listing {
        topic: None,
        category: None,
        position: ambre_bus::Rank::new(3),
        key,
    }
}

fn root_names(doc: &LoroDoc) -> Vec<String> {
    let LoroValue::Map(roots) = doc.get_value() else {
        return Vec::new();
    };
    let mut names: Vec<String> = roots.keys().cloned().collect();
    names.sort();
    names
}

// --- MURMURE-031, MURMURE-035, MURMURE-036 ---

/// A space is one document: a header naming the space, its name, and no
/// member list. Its members are the relay's rows for that document.
#[test]
fn a_new_space_is_one_document_that_holds_no_member() {
    let space_id = Id::<Space>::mint();
    let space = SpaceState::create(space_id, &crate::logic::fit_name("Acme"), NOW).expect("create");
    assert_eq!(space.document_id(), space_id.document_id());
    assert_eq!(
        space.name().as_ref().map(ambre_core::Validated::as_str),
        Some("Acme")
    );
    let header = crate::logic::document::schema::header(space.doc());
    assert_eq!(
        crate::logic::document::schema::string(&header, HeaderKey::Kind).as_deref(),
        Some("space")
    );
    assert_eq!(
        crate::logic::document::schema::string(&header, HeaderKey::Space),
        Some(space_id.to_string())
    );
    assert_eq!(read_version(space.doc()), Ok(SCHEMA_VERSION));
    assert_eq!(root_names(space.doc()), ["header", "meta", "space"]);
    assert!(space.catalogue().is_empty());
}

#[test]
fn a_space_reopens_from_its_payloads() {
    let space_id = Id::<Space>::mint();
    let mut space = SpaceState::create(space_id, &crate::logic::fit_name("Acme"), NOW)
        .expect("create")
        .identify();
    let first = space.export_all().expect("export");
    let public = channel(ChannelType::Public, "general");
    let delta = space
        .list_channel(&public, &listing(sealed(1)))
        .expect("list");
    let reopened = SpaceState::open(space_id, &[(&first).into(), (&delta).into()]).expect("open");
    assert_eq!(
        reopened.name().as_ref().map(ambre_core::Validated::as_str),
        Some("Acme")
    );
    assert_eq!(reopened.catalogue(), space.catalogue());
}

#[test]
fn a_document_of_another_space_is_refused() {
    let space = SpaceState::create(Id::<Space>::mint(), &crate::logic::fit_name("Acme"), NOW)
        .expect("create");
    let other = Id::<Space>::mint();
    let refused = SpaceState::open(other, &[(&space.export_all().expect("export")).into()]);
    assert_eq!(
        refused.err(),
        Some(MurmureError::ForeignSpace {
            document_id: other.document_id(),
            found: space.space_id(),
        })
    );
}

#[test]
fn a_channel_document_is_no_space() {
    let public = channel(ChannelType::Public, "general");
    let space_id = Id::<Space>::mint();
    let refused = SpaceState::open(
        space_id,
        &[(&public
            .snapshot(public.meta_id().document_id())
            .expect("snapshot"))
            .into()],
    );
    assert!(matches!(
        refused,
        Err(MurmureError::WrongKind {
            expected: DocumentKind::Space,
            ..
        })
    ));
}

// --- MURMURE-037, MURMURE-033, MURMURE-157 ---

/// A listed channel carries its name, topic, category, position and key.
/// The key is the sealed value the Sync worker produced, stored and answered
/// unopened: the engine has no key to open it with.
#[test]
fn a_listed_channel_carries_its_name_topic_category_position_and_key() {
    let mut space = SpaceState::create(Id::<Space>::mint(), &crate::logic::fit_name("Acme"), NOW)
        .expect("create")
        .identify();
    let category = Id::<Category>::mint();
    space
        .put_category(
            category,
            &crate::logic::fit_name("Teams"),
            ambre_bus::Rank::new(1),
        )
        .expect("category");
    let public = channel(ChannelType::Public, "budget");
    let figures = topic("the weekly figures");
    space
        .list_channel(
            &public,
            &Listing {
                topic: Some(&figures),
                category: Some(category),
                position: ambre_bus::Rank::new(2),
                key: sealed(7),
            },
        )
        .expect("list");

    let [entry] = space.catalogue().try_into().expect("one entry");
    assert_eq!(entry.channel_id, public.channel_id());
    assert_eq!(entry.name.as_str(), "budget");
    assert_eq!(entry.topic, Some(figures));
    assert_eq!(entry.category, Some(category));
    assert_eq!(entry.position, ambre_bus::Rank::new(2));
    assert_eq!(space.sealed_key(public.channel_id()), Ok(sealed(7)));
    let [category_view] = space.categories().try_into().expect("one category");
    assert_eq!(category_view.name.as_str(), "Teams");
}

#[test]
fn an_unset_topic_and_category_are_absent_keys() {
    let mut space = SpaceState::create(Id::<Space>::mint(), &crate::logic::fit_name("Acme"), NOW)
        .expect("create")
        .identify();
    let public = channel(ChannelType::Public, "general");
    space
        .list_channel(
            &public,
            &Listing {
                topic: None,
                category: None,
                position: ambre_bus::Rank::new(0),
                key: sealed(1),
            },
        )
        .expect("list");
    let [entry] = space.catalogue().try_into().expect("one entry");
    assert_eq!((entry.topic, entry.category), (None, None));
}

/// Holds `MURMURE-018`: a public channel with no name lists with no `name`
/// key, never an empty string.
#[test]
fn an_unnamed_channel_lists_with_no_name_key() {
    let mut space = SpaceState::create(Id::<Space>::mint(), &crate::logic::fit_name("Acme"), NOW)
        .expect("create")
        .identify();
    let unnamed = ChannelState::create(Id::<Channel>::mint(), ChannelType::Public, None, NOW)
        .expect("create");
    space
        .list_channel(
            &unnamed,
            &Listing {
                topic: None,
                category: None,
                position: ambre_bus::Rank::new(0),
                key: sealed(1),
            },
        )
        .expect("list");
    let doc = LoroDoc::new();
    doc.import(space.export_all().expect("export").as_bytes())
        .expect("import");
    let entry = doc
        .get_map(crate::logic::document::schema::Root::Catalogue.as_str())
        .get_deep_value()
        .into_map()
        .expect("a map");
    let entry = entry
        .get(&unnamed.channel_id().to_string())
        .cloned()
        .and_then(|value| value.into_map().ok())
        .expect("one entry");
    assert!(
        !entry.contains_key(crate::logic::document::schema::EntryKey::Name.as_str()),
        "{entry:?}"
    );
    let [listed] = space.catalogue().try_into().expect("one entry");
    assert_eq!(listed.name.as_str(), "");
}

#[test]
fn a_channel_the_catalogue_does_not_list_has_no_key() {
    let space = SpaceState::create(Id::<Space>::mint(), &crate::logic::fit_name("Acme"), NOW)
        .expect("create");
    let absent = Id::<Channel>::mint();
    assert_eq!(
        space.sealed_key(absent),
        Err(MurmureError::NotListed(absent))
    );
}

// --- MURMURE-044, MURMURE-045 ---

/// A rotation reseals one entry: its key changes, and nothing else of the
/// catalogue does. A peer replaying the delta holds the new key. The same
/// key, or a channel the catalogue does not list, writes nothing.
#[test]
fn a_reseal_replaces_the_key_and_nothing_else() {
    let space_id = Id::<Space>::mint();
    let mut space = SpaceState::create(space_id, &crate::logic::fit_name("Acme"), NOW)
        .expect("create")
        .identify();
    let first = space.export_all().expect("export");
    let category = Id::<Category>::mint();
    let named = space
        .put_category(
            category,
            &crate::logic::fit_name("Teams"),
            ambre_bus::Rank::new(1),
        )
        .expect("category");
    let (budget, general) = (
        channel(ChannelType::Public, "budget"),
        channel(ChannelType::Public, "general"),
    );
    let figures = topic("the weekly figures");
    let listed = [
        space
            .list_channel(
                &budget,
                &Listing {
                    topic: Some(&figures),
                    category: Some(category),
                    position: ambre_bus::Rank::new(2),
                    key: sealed(1),
                },
            )
            .expect("list"),
        space
            .list_channel(&general, &listing(sealed(2)))
            .expect("list"),
    ];
    let before = space.catalogue();

    let delta = space
        .reseal_channel(budget.channel_id(), &sealed(9))
        .expect("reseal")
        .expect("a delta");
    assert_eq!(space.catalogue(), before, "every field but the key stays");
    assert_eq!(space.sealed_key(budget.channel_id()), Ok(sealed(9)));
    assert_eq!(space.sealed_key(general.channel_id()), Ok(sealed(2)));
    let peer = SpaceState::open(
        space_id,
        &[
            (&first).into(),
            (&named).into(),
            (&listed[0]).into(),
            (&listed[1]).into(),
            (&delta).into(),
        ],
    )
    .expect("open");
    assert_eq!(peer.sealed_key(budget.channel_id()), Ok(sealed(9)));
    assert_eq!(peer.catalogue(), before);

    let version = space.version();
    assert_eq!(
        space.reseal_channel(budget.channel_id(), &sealed(9)),
        Ok(None)
    );
    assert_eq!(
        space.reseal_channel(Id::<Channel>::mint(), &sealed(3)),
        Ok(None)
    );
    assert_eq!(space.version(), version, "nothing to change writes nothing");
}

// --- MURMURE-014 ---

/// Every member of the space reads the catalogue, so a private channel or a
/// direct message never enters it, and the refusal writes nothing.
#[test]
fn the_catalogue_refuses_a_private_channel_and_a_direct_message() {
    let mut space = SpaceState::create(Id::<Space>::mint(), &crate::logic::fit_name("Acme"), NOW)
        .expect("create")
        .identify();
    let before = space.version();
    for channel_type in [ChannelType::Private, ChannelType::Direct] {
        let closed = channel(channel_type, "board");
        assert_eq!(
            space.list_channel(&closed, &listing(sealed(1))),
            Err(MurmureError::NotPublic(closed.channel_id()))
        );
    }
    assert_eq!(space.version(), before);
    assert!(space.catalogue().is_empty());
}

// --- MURMURE-038 ---

/// Listing writes the space document and nothing else: no document of the
/// channel moves, and the space holds no member list for it.
#[test]
fn listing_a_channel_writes_the_space_document_alone() {
    let mut space = SpaceState::create(Id::<Space>::mint(), &crate::logic::fit_name("Acme"), NOW)
        .expect("create")
        .identify();
    let public = channel(ChannelType::Public, "general");
    let meta_before = public
        .export_all(public.meta_id().document_id())
        .expect("meta");
    let active_before = public
        .export_all(public.active_id().document_id())
        .expect("active");
    space
        .list_channel(&public, &listing(sealed(1)))
        .expect("list");
    assert_eq!(
        public
            .export_all(public.meta_id().document_id())
            .expect("meta"),
        meta_before
    );
    assert_eq!(
        public
            .export_all(public.active_id().document_id())
            .expect("active"),
        active_before
    );
    assert_eq!(
        root_names(space.doc()),
        ["channels", "header", "meta", "peers", "space"]
    );
}

// --- MURMURE-247 ---

/// Unlisting a deleted channel removes its entry, its sealed key with it,
/// and leaves every other entry. A peer that replays the delta lists it no
/// more. A channel the catalogue does not list writes nothing.
#[test]
fn unlisting_a_channel_removes_its_entry_and_leaves_the_others() {
    let space_id = Id::<Space>::mint();
    let mut space = SpaceState::create(space_id, &crate::logic::fit_name("Acme"), NOW)
        .expect("create")
        .identify();
    let first = space.export_all().expect("export");
    let (gone, kept) = (
        channel(ChannelType::Public, "budget"),
        channel(ChannelType::Public, "general"),
    );
    let listed = [
        space
            .list_channel(&gone, &listing(sealed(1)))
            .expect("list"),
        space
            .list_channel(&kept, &listing(sealed(2)))
            .expect("list"),
    ];

    let delta = space
        .unlist_channel(gone.channel_id())
        .expect("unlist")
        .expect("a delta");
    let [entry] = space.catalogue().try_into().expect("one entry left");
    assert_eq!(entry.channel_id, kept.channel_id());
    assert_eq!(
        space.sealed_key(gone.channel_id()),
        Err(MurmureError::NotListed(gone.channel_id()))
    );
    assert_eq!(space.sealed_key(kept.channel_id()), Ok(sealed(2)));
    let peer = SpaceState::open(
        space_id,
        &[
            (&first).into(),
            (&listed[0]).into(),
            (&listed[1]).into(),
            (&delta).into(),
        ],
    )
    .expect("open");
    assert_eq!(peer.catalogue(), space.catalogue());

    let before = space.version();
    assert_eq!(space.unlist_channel(gone.channel_id()), Ok(None));
    assert_eq!(space.version(), before, "an absent entry writes nothing");
}

// --- MURMURE-962 ---

/// A delete stays in the entry of its channel, with its first date, until a
/// restore clears it. Nothing else of the entry moves, the other channel keeps
/// its own, and a peer reads the same. A clear made after the delete wins
/// over it, in whatever order a peer takes the two.
#[test]
fn the_delete_of_a_listed_channel_stays_in_its_entry_until_a_restore() {
    let space_id = Id::<Space>::mint();
    let mut space = SpaceState::create(space_id, &crate::logic::fit_name("Acme"), NOW)
        .expect("create")
        .identify();
    let mut payloads = vec![space.export_all().expect("export")];
    let channels = [
        channel(ChannelType::Public, "plans"),
        channel(ChannelType::Public, "general"),
    ];
    for channel in &channels {
        payloads.push(
            space
                .list_channel(channel, &listing(sealed(1)))
                .expect("list"),
        );
    }
    let id = channels[0].channel_id();
    let whole = space.catalogue();
    let later = Instant::<Authored>::new(NOW.get() + 1);

    let deleted = space.mark_deleted(id, NOW).expect("mark").expect("a delta");
    assert_eq!(
        space.mark_deleted(id, later),
        Ok(None),
        "the first date stays"
    );
    let dates = |space: &SpaceState| {
        let of = |id| {
            space
                .catalogue()
                .iter()
                .find(|e| e.channel_id == id)?
                .deleted_at
        };
        channels.each_ref().map(|c| of(c.channel_id()))
    };
    assert_eq!(dates(&space), [Some(NOW), None]);
    let cleared = space.clear_deleted(id).expect("clear").expect("a delta");
    assert_eq!(space.clear_deleted(id), Ok(None));
    assert_eq!(space.catalogue(), whole);
    let absent = Id::<Channel>::mint();
    assert_eq!(space.mark_deleted(absent, NOW), Ok(None));

    for order in [[&deleted, &cleared], [&cleared, &deleted]] {
        let all: Vec<_> = payloads.iter().chain(order).map(Into::into).collect();
        let peer = SpaceState::open(space_id, &all).expect("open");
        assert_eq!(peer.catalogue(), whole);
    }
}

/// `MURMURE-968`: a new topic and category replace the old ones, and an empty
/// placing clears both. The rest of the entry stays, and the other entry too.
#[test]
fn a_listed_channel_changes_its_topic_and_its_category_alone() {
    let space_id = Id::<Space>::mint();
    let mut space = SpaceState::create(space_id, &crate::logic::fit_name("Acme"), NOW)
        .expect("create")
        .identify();
    let channels = [
        channel(ChannelType::Public, "plans"),
        channel(ChannelType::Public, "general"),
    ];
    for channel in &channels {
        space
            .list_channel(channel, &listing(sealed(1)))
            .expect("list");
    }
    let id = channels[0].channel_id();
    let before = space.catalogue();
    let base = space.export_all().expect("export");
    let mut peer = SpaceState::open(space_id, &[(&base).into()]).expect("open");
    let placed = crate::message::ChannelPlacing {
        topic: Validated::<ChannelTopic>::parse("what comes next").ok(),
        category: Some(Id::mint()),
    };
    for placing in [placed, crate::message::ChannelPlacing::default()] {
        let delta = space
            .place_channel(id, &placing)
            .expect("place")
            .expect("a delta");
        peer.apply_remote((&delta).into()).expect("apply");
        let mut expected = before.clone();
        let entry = expected
            .iter_mut()
            .find(|e| e.channel_id == id)
            .expect("listed");
        (entry.topic, entry.category) = (placing.topic, placing.category);
        assert_eq!(space.catalogue(), expected);
        assert_eq!(peer.catalogue(), expected);
    }
    assert_eq!(
        space.place_channel(Id::mint(), &crate::message::ChannelPlacing::default()),
        Ok(None),
        "an unlisted channel writes nothing"
    );
}

// --- MURMURE-767, MURMURE-770 ---

/// A space created with a mark stores its initials and its colour in the `space` map. A peer
/// that opens it reads the same mark. A space created with no mark writes no mark key: an
/// unset property is an absent key.
#[test]
fn a_marked_space_stores_its_initials_and_its_colour_for_every_member() {
    let space_id = Id::<Space>::mint();
    let mark = ambre_bus::SpaceMark {
        initials: Validated::<ambre_bus::SpaceInitials>::parse("ns").expect("initials"),
        colour: ambre_bus::SpaceColour::Amber,
    };
    let space = SpaceState::create_marked(
        space_id,
        &crate::logic::fit_name("North Studio"),
        Some(&mark),
        NOW,
    )
    .expect("create");
    assert_eq!(space.mark(), Some(mark.clone()), "the mark reads at once");
    let space = space.identify();
    let first = space.export_all().expect("export");
    let reopened = SpaceState::open(space_id, &[(&first).into()]).expect("open");
    assert_eq!(reopened.mark(), Some(mark));
    let map = crate::logic::document::schema::space(reopened.doc());
    assert_eq!(
        crate::logic::document::schema::string(
            &map,
            crate::logic::document::schema::SpaceKey::Colour
        )
        .as_deref(),
        Some("amber")
    );
    assert_eq!(
        crate::logic::document::schema::string(
            &map,
            crate::logic::document::schema::SpaceKey::Initials
        )
        .as_deref(),
        Some("NS")
    );

    let plain = SpaceState::create(Id::<Space>::mint(), &crate::logic::fit_name("Acme"), NOW)
        .expect("create");
    assert_eq!(plain.mark(), None);
    let map = crate::logic::document::schema::space(plain.doc());
    assert!(!map.contains(crate::logic::document::schema::SpaceKey::Initials));
    assert!(!map.contains(crate::logic::document::schema::SpaceKey::Colour));
}

/// The initials of a mark are one or two letters or digits, kept in capitals. A name gives
/// its own. The colour of an unmarked space is the same on every device.
#[test]
fn the_initials_of_a_mark_take_one_or_two_letters() {
    use ambre_bus::SpaceInitials;
    assert_eq!(
        Validated::<SpaceInitials>::parse(" ab ").map(|i| i.as_str().to_owned()),
        Ok("AB".to_owned())
    );
    assert!(Validated::<SpaceInitials>::parse("").is_err());
    assert!(Validated::<SpaceInitials>::parse("abc").is_err());
    assert!(Validated::<SpaceInitials>::parse("a!").is_err());
    let of =
        |name| SpaceInitials::of_name(&crate::logic::fit_name(name)).map(|i| i.as_str().to_owned());
    assert_eq!(of("Open Collective").as_deref(), Some("OC"));
    assert_eq!(of("Family").as_deref(), Some("FA"));
    assert_eq!(of("!!"), None);
    let space = Id::<Space>::mint();
    assert_eq!(
        ambre_bus::SpaceColour::of_space(space),
        ambre_bus::SpaceColour::of_space(space)
    );
    for colour in ambre_bus::SpaceColour::ALL {
        assert_eq!(ambre_bus::SpaceColour::of_word(colour.word()), Some(colour));
    }
}
