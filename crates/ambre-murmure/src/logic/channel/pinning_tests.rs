use super::*;

/// The places kept are those of the pins of the last list. A channel that
/// pins and unpins for a year keeps no place of a pin that is gone.
#[test]
fn a_place_goes_with_its_pin() {
    let segment = Id::<Segment>::mint();
    let (kept, gone, absent) = (
        (segment, Id::<Message>::mint()),
        (segment, Id::<Message>::mint()),
        (segment, Id::<Message>::mint()),
    );
    let map = ContainerID::new_root("m", loro::ContainerType::Map);
    let mut places = PinPlaces::default();
    places.maps.extend([(kept, map.clone()), (gone, map)]);
    places.missed.insert(absent, Count::<Messages>::new(1));
    places.forget_past(&HashSet::from([kept]));
    assert_eq!(places.maps.keys().collect::<Vec<_>>(), [&kept]);
    assert!(places.missed.is_empty());
}
