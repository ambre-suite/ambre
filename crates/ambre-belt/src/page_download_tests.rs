use super::{look, settled, take};

/// A fresh directory under the system temporary directory.
fn dir() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("belt-dl-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("a directory");
    dir
}

/// Firefox's sequence: an empty file under the final name beside a
/// `.part`, then the `.part` moved onto the name. No look takes the
/// empty file, and the moved one is taken once a second look agrees.
#[test]
fn a_download_is_taken_once_two_looks_agree_with_no_partial_file() {
    let dir = dir();
    let (name, part) = (dir.join("a.md"), dir.join("a.md.part"));
    std::fs::write(&name, b"").expect("the empty file");
    let first = look(&dir);
    assert_eq!(settled(&[], &first), None, "one look is not enough");
    std::fs::write(&part, b"# A").expect("the partial file");
    let second = look(&dir);
    assert_eq!(settled(&first, &second), None, "a partial file is left");
    std::fs::rename(&part, &name).expect("the move");
    let third = look(&dir);
    assert_eq!(settled(&second, &third), None, "the sizes moved");
    let fourth = look(&dir);
    let path = settled(&third, &fourth).expect("two looks agree");
    assert_eq!(take(path), Some(("a.md".to_owned(), b"# A".to_vec())));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A file a look listed and that left before the read is no download
/// yet: the wait goes on instead of failing.
#[test]
fn a_file_gone_between_the_look_and_the_read_is_not_taken() {
    let dir = dir();
    let name = dir.join("a.md");
    std::fs::write(&name, b"# A").expect("the file");
    let seen = look(&dir);
    let path = settled(&seen, &seen).expect("two looks agree").clone();
    std::fs::remove_file(&name).expect("the browser moves it away");
    assert_eq!(take(&path), None);
    let _ = std::fs::remove_dir_all(&dir);
}
