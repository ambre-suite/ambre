define_layout_version! {
    /// A test layout family.
    pub enum Shape {
        /// The first layout.
        V1 = 1,
        /// The second layout.
        V2 = 2,
    }
    current = V2;
}

#[test]
fn a_layout_reads_back_from_its_byte_and_an_unknown_byte_reads_as_none() {
    assert_eq!(Shape::CURRENT, Shape::V2);
    assert_eq!(Shape::from_byte(Shape::V1.byte()), Some(Shape::V1));
    assert_eq!(Shape::from_byte(Shape::CURRENT.byte()), Some(Shape::V2));
    assert_eq!(Shape::from_byte(0), None);
    assert_eq!(Shape::from_byte(3), None);
    assert_eq!(Shape::SIZE, crate::Count::<crate::Octets>::new(1));
}
