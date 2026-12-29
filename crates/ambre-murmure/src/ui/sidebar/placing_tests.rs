use super::super::{SidebarGroup, SidebarSection};
use super::*;
use crate::message::CatalogueEntry;
use ambre_bus::MemberChannel;
use ambre_core::{Name, Validated};

fn name(text: &str) -> Validated<Name> {
    Validated::<Name>::parse(text).expect("a name")
}

fn category(text: &str, position: u32) -> CategoryView {
    CategoryView {
        id: Id::<Category>::mint(),
        name: name(text),
        position: Rank::new(position),
    }
}

fn hint(channel_id: Id<Channel>, category: Option<Id<Category>>) -> ChannelName {
    ChannelName {
        channel_id,
        name: name("leadership"),
        category,
    }
}

/// The groups of `sections`, each with the names it holds.
fn drawn(sections: &[SidebarSection]) -> Vec<(SidebarGroup, Vec<String>)> {
    let name = |e: &super::super::SidebarEntry| {
        let name = e.name.clone().map(Validated::into_string);
        name.unwrap_or_default()
    };
    sections
        .iter()
        .map(|s| (s.group, s.entries.iter().map(name).collect()))
        .collect()
}

/// `MURMURE-994`: a private channel shows in its category, after the public
/// ones, from the hint of the listing and then from its `meta`. With no
/// category, or with one its space holds no more, it is among the private ones.
#[test]
fn a_private_channel_shows_in_the_category_of_its_space() {
    let space = Id::<Space>::mint();
    let (design, leadership) = (Id::<Channel>::mint(), Id::<Channel>::mint());
    let (product, brand) = (category("Product", 0), category("Brand", 1));
    let member = |channel_id, place| MemberChannel {
        channel_id,
        place,
        members: None,
    };
    let mut sidebar = Sidebar::default();
    sidebar.set_member_channels(
        vec![
            member(leadership, ChannelPlace::Private(space)),
            member(design, ChannelPlace::Public(space)),
        ],
        &[space],
    );
    let listed = CatalogueEntry {
        channel_id: design,
        name: name("zebra"),
        topic: None,
        category: Some(product.id),
        position: Rank::FIRST,
        deleted_at: None,
    };
    let held = vec![brand.clone(), product.clone()];
    sidebar.set_catalogue(space, None, held, vec![listed.clone()]);
    let in_category = |category: Id<Category>| SidebarGroup::Category {
        space,
        category: Some(category),
    };
    let both = vec!["zebra".to_owned(), "leadership".to_owned()];
    let alone = vec!["leadership".to_owned()];

    sidebar.set_hints(&[hint(leadership, None)]);
    assert_eq!(
        drawn(&sidebar.sections()),
        [
            (in_category(product.id), vec!["zebra".to_owned()]),
            (SidebarGroup::Private, alone.clone())
        ]
    );
    sidebar.set_hints(&[hint(leadership, Some(product.id))]);
    assert_eq!(
        drawn(&sidebar.sections()),
        [(in_category(product.id), both.clone())]
    );
    sidebar.set_placing(
        leadership,
        ChannelPlacing {
            topic: None,
            category: Some(brand.id),
        },
    );
    assert_eq!(
        drawn(&sidebar.sections())[1],
        (in_category(brand.id), alone.clone()),
        "its meta wins, and a category with no public channel shows"
    );
    sidebar.set_catalogue(space, None, vec![product], vec![listed.clone()]);
    assert_eq!(
        drawn(&sidebar.sections())[1],
        (SidebarGroup::Private, alone.clone()),
        "its category is gone"
    );
    sidebar.set_catalogue(space, None, Vec::new(), vec![listed]);
    let outside = SidebarGroup::Category {
        space,
        category: None,
    };
    assert_eq!(
        drawn(&sidebar.sections()),
        [
            (outside, vec!["zebra".to_owned()]),
            (SidebarGroup::Private, alone)
        ],
        "a public channel still shows"
    );
}

/// `MURMURE-994`: a category of another space is none of this one's.
#[test]
fn a_category_of_another_space_places_no_channel() {
    let (mine, other) = (Id::<Space>::mint(), Id::<Space>::mint());
    let channel = Id::<Channel>::mint();
    let foreign = category("Theirs", 0);
    let mut sidebar = Sidebar::default();
    sidebar.set_member_channels(
        vec![MemberChannel {
            channel_id: channel,
            place: ChannelPlace::Private(mine),
            members: None,
        }],
        &[mine, other],
    );
    sidebar.set_catalogue(mine, None, Vec::new(), Vec::new());
    sidebar.set_catalogue(other, None, vec![foreign.clone()], Vec::new());
    sidebar.set_hints(&[hint(channel, Some(foreign.id))]);
    let groups: Vec<_> = sidebar.sections().iter().map(|s| s.group).collect();
    assert_eq!(groups, [SidebarGroup::Private]);
}

/// A new category comes after every other of its space, whatever the order the
/// catalogue gives them in.
#[test]
fn a_new_category_comes_last() {
    let space = Id::<Space>::mint();
    let mut sidebar = Sidebar::default();
    assert_eq!(sidebar.next_category(space), Rank::FIRST);
    let held = vec![category("Brand", 4), category("Product", 0)];
    sidebar.set_catalogue(space, None, held, Vec::new());
    assert_eq!(sidebar.next_category(space), Rank::new(5));
}
