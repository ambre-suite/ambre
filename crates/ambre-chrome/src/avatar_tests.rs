use super::*;

/// Two words give a letter each, one word its first two, and a name with
/// no letter a dash (`PROFILE-002`).
#[test]
fn initials_come_from_the_first_two_words_or_letters() {
    assert_eq!(avatar_initials("Alice"), "AL");
    assert_eq!(avatar_initials("ada lovelace byron"), "AL");
    assert_eq!(avatar_initials("  Bob  Marley "), "BM");
    assert_eq!(avatar_initials("é"), "É");
    assert_eq!(avatar_initials("   "), "-");
    assert_eq!(avatar_initials(""), "-");
}
