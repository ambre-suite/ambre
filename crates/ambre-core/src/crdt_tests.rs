use super::CrdtName;

crate::crdt_names! {
    /// Two roots of a test schema.
    enum Root: ContainerName {
        Board = "board",
        Layers = "layers",
    }
}

crate::crdt_names! {
    /// A key spelled through another set.
    enum Key: FieldKey {
        Board = Root::Board.as_str(),
        Width = "w",
    }
}

#[test]
fn no_commit_origin_is_a_prefix_of_another() {
    use super::CommitOrigin;
    for a in CommitOrigin::ALL {
        for b in CommitOrigin::ALL {
            if a != b {
                assert!(
                    !b.as_str().starts_with(a.as_str()),
                    "excluding {a:?} by prefix would also exclude {b:?}"
                );
            }
        }
    }
}

#[test]
fn a_name_reads_back_from_its_spelling_and_a_stranger_does_not() {
    for name in Root::ALL {
        assert_eq!(Root::parse(name.as_str()), Some(*name));
    }
    assert_eq!(Key::parse("board"), Some(Key::Board));
    assert_eq!(Key::Width.as_str(), "w");
    assert_eq!(Root::parse("w"), None);
    assert_eq!(<Key as CrdtName>::as_str(Key::Width), "w");
    assert_eq!(<Root as CrdtName>::as_str(Root::Layers), "layers");
}

/// A generic reader names the set by its role trait alone, and reads the
/// spelling and the set through it.
#[test]
fn a_role_trait_reads_the_set_it_bounds() {
    fn first<K: super::FieldKey>() -> Option<&'static str> {
        K::ALL.first().map(|key| key.as_str())
    }
    assert_eq!(first::<Key>(), Some("board"));
}
