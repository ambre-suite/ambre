use super::*;

#[test]
fn a_fenced_block_keeps_its_info_and_a_task_its_box() {
    let events = read("```rust x\nfn f() {}\n```\n\n- [x] done\n");
    assert_eq!(
        events.first(),
        Some(&MdEvent::Start(MdTag::CodeBlock(MdCodeBlock::Fenced(
            "rust x".to_owned()
        ))))
    );
    assert!(events.contains(&MdEvent::TaskListMarker(true)));
    assert!(events.contains(&MdEvent::Start(MdTag::List(MdList::Bullet))));
}
