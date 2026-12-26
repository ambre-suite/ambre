//! The history on a bare document, with no application around it.

use ambre_core::crdt::CommitOrigin;
use ambre_core::{Availability, HistoryStep};
use loro::{Container, LoroDoc, LoroMap, LoroValue};

use super::{Replayed, UndoHistory};

/// Write `key` = `value` in the root map `m` and commit, as a user edit.
fn write(doc: &LoroDoc, history: &UndoHistory, key: &str, value: i64) {
    history.seal();
    doc.get_map("m")
        .insert(key, value)
        .expect("a root map takes a value");
    doc.commit();
}

/// Replay one step and commit it under the replay origin.
fn replay(doc: &LoroDoc, history: &UndoHistory, step: HistoryStep) -> Replayed {
    let replayed = history.write(doc, step);
    doc.set_next_commit_origin(CommitOrigin::Recorded.as_str());
    doc.commit();
    replayed
}

fn read(doc: &LoroDoc, key: &str) -> Option<LoroValue> {
    doc.get_map("m").get(key).and_then(|v| v.into_value().ok())
}

#[test]
fn an_undo_writes_the_value_back_and_a_redo_writes_it_again() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    write(&doc, &history, "a", 1);
    write(&doc, &history, "a", 2);
    assert_eq!(replay(&doc, &history, HistoryStep::Undo), Replayed::Step);
    assert_eq!(read(&doc, "a"), Some(LoroValue::I64(1)));
    assert_eq!(replay(&doc, &history, HistoryStep::Undo), Replayed::Step);
    assert_eq!(read(&doc, "a"), None);
    assert_eq!(history.can_undo(), Availability::Disabled);
    assert_eq!(replay(&doc, &history, HistoryStep::Redo), Replayed::Step);
    assert_eq!(replay(&doc, &history, HistoryStep::Redo), Replayed::Step);
    assert_eq!(read(&doc, "a"), Some(LoroValue::I64(2)));
    assert_eq!(history.can_redo(), Availability::Disabled);
}

/// A command that fails midway takes its own step back over several
/// commits, and no redo writes it again. The step before it stays.
#[test]
fn a_withdrawn_step_is_taken_back_and_forgotten() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    write(&doc, &history, "a", 1);
    history.seal();
    for value in [2, 3] {
        doc.get_map("m").insert("a", value).expect("a write");
        doc.get_map("m").insert("b", value).expect("a write");
        doc.commit();
    }
    assert_eq!(history.withdraw(&doc), Replayed::Step);
    doc.set_next_commit_origin(CommitOrigin::Recorded.as_str());
    doc.commit();
    assert_eq!(read(&doc, "a"), Some(LoroValue::I64(1)));
    assert_eq!(read(&doc, "b"), None);
    assert_eq!(history.can_redo(), Availability::Disabled);
    assert_eq!(replay(&doc, &history, HistoryStep::Undo), Replayed::Step);
    assert_eq!(read(&doc, "a"), None);
}

/// A command that recorded no step withdraws nothing: the step of the
/// command before it is never taken back.
#[test]
fn a_command_with_no_step_withdraws_nothing() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    write(&doc, &history, "a", 1);
    history.seal();
    let before = doc.oplog_vv();
    assert_eq!(history.withdraw(&doc), Replayed::Nothing);
    doc.commit();
    assert_eq!(doc.oplog_vv(), before);
    assert_eq!(read(&doc, "a"), Some(LoroValue::I64(1)));
    assert_eq!(history.can_undo(), Availability::Enabled);
}

/// A commit the history cannot replay: a counter.
fn lose(doc: &LoroDoc) {
    doc.get_counter("lost")
        .increment(1.0)
        .expect("a counter counts");
    doc.commit();
}

/// Take back the write of `key` the held command made, under the replay
/// origin, as the caller of a failed command does.
fn take_back(doc: &LoroDoc, key: &str) {
    doc.get_map("m").delete(key).expect("a key leaves");
    doc.set_next_commit_origin(CommitOrigin::Recorded.as_str());
    doc.commit();
}

/// `UNDO-021`: a held command that fails gives the history back as
/// it stood, both sides, even after a commit no step replays.
#[test]
fn a_failed_hold_gives_back_both_sides_after_a_lost_commit() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    write(&doc, &history, "a", 1);
    write(&doc, &history, "a", 2);
    assert_eq!(replay(&doc, &history, HistoryStep::Undo), Replayed::Step);
    history.hold();
    doc.get_map("m").insert("b", 1).expect("a write");
    doc.commit();
    lose(&doc);
    assert_eq!(history.withdraw(&doc), Replayed::Nothing);
    take_back(&doc, "b");
    history.restore();
    assert_eq!(history.depth(), ambre_core::index::Len::of(1));
    assert_eq!(replay(&doc, &history, HistoryStep::Redo), Replayed::Step);
    assert_eq!(read(&doc, "a"), Some(LoroValue::I64(2)));
    assert_eq!(replay(&doc, &history, HistoryStep::Undo), Replayed::Step);
    assert_eq!(replay(&doc, &history, HistoryStep::Undo), Replayed::Step);
    assert_eq!(read(&doc, "a"), None);
    assert_eq!(read(&doc, "b"), None);
}

/// `UNDO-021`: a held command whose step is withdrawn leaves the
/// steps before it, and the redo side, as they stood.
#[test]
fn a_withdrawn_hold_keeps_the_redo_side() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    write(&doc, &history, "a", 1);
    write(&doc, &history, "a", 2);
    assert_eq!(replay(&doc, &history, HistoryStep::Undo), Replayed::Step);
    history.hold();
    doc.get_map("m").insert("b", 1).expect("a write");
    doc.commit();
    assert_eq!(history.withdraw(&doc), Replayed::Step);
    doc.set_next_commit_origin(CommitOrigin::Recorded.as_str());
    doc.commit();
    history.restore();
    assert_eq!(read(&doc, "b"), None);
    assert_eq!(replay(&doc, &history, HistoryStep::Redo), Replayed::Step);
    assert_eq!(read(&doc, "a"), Some(LoroValue::I64(2)));
}

/// A held command that completes puts its one step on top of the held
/// steps, and clears the redo side as any step does.
#[test]
fn a_released_hold_puts_its_step_on_top() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    write(&doc, &history, "a", 1);
    write(&doc, &history, "a", 2);
    assert_eq!(replay(&doc, &history, HistoryStep::Undo), Replayed::Step);
    history.hold();
    assert_eq!(history.can_undo(), Availability::Enabled);
    for value in [1, 2] {
        doc.get_map("m").insert("b", value).expect("a write");
        doc.commit();
    }
    history.release();
    assert_eq!(history.can_redo(), Availability::Disabled);
    assert_eq!(history.depth(), ambre_core::index::Len::of(2));
    assert_eq!(replay(&doc, &history, HistoryStep::Undo), Replayed::Step);
    assert_eq!(read(&doc, "b"), None);
    assert_eq!(replay(&doc, &history, HistoryStep::Undo), Replayed::Step);
    assert_eq!(read(&doc, "a"), None);
}

/// A held command that recorded no step gives the redo side back.
#[test]
fn a_released_hold_with_no_step_keeps_the_redo_side() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    write(&doc, &history, "a", 1);
    assert_eq!(replay(&doc, &history, HistoryStep::Undo), Replayed::Step);
    history.hold();
    history.release();
    assert_eq!(history.can_redo(), Availability::Enabled);
}

/// A held command that completes after a commit no step replays
/// forgets the held steps: no undo walks past that commit.
#[test]
fn a_released_hold_after_a_lost_commit_forgets_the_held_steps() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    write(&doc, &history, "a", 1);
    history.hold();
    lose(&doc);
    doc.get_map("m").insert("b", 1).expect("a write");
    doc.commit();
    history.release();
    assert_eq!(history.depth(), ambre_core::index::Len::of(1));
    assert_eq!(replay(&doc, &history, HistoryStep::Undo), Replayed::Step);
    assert_eq!(history.can_undo(), Availability::Disabled);
    assert_eq!(read(&doc, "a"), Some(LoroValue::I64(1)));
}

/// A new identity forgets the held steps too: they name the old one.
#[test]
fn a_new_identity_forgets_the_held_steps() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    write(&doc, &history, "a", 1);
    history.hold();
    history.clear();
    history.restore();
    assert_eq!(history.can_undo(), Availability::Disabled);
}

#[test]
fn an_empty_side_writes_nothing() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    let before = doc.oplog_vv();
    assert_eq!(replay(&doc, &history, HistoryStep::Undo), Replayed::Nothing);
    assert_eq!(doc.oplog_vv(), before);
}

/// `UNDO-007`: a key a peer wrote after the edit keeps the peer's value.
#[test]
fn an_undo_keeps_a_later_write_of_a_peer() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    write(&doc, &history, "a", 1);
    let peer = LoroDoc::new();
    peer.import(
        &doc.export(loro::ExportMode::all_updates())
            .expect("an export"),
    )
    .expect("an import");
    peer.get_map("m").insert("a", 9).expect("a write");
    peer.commit();
    doc.import(
        &peer
            .export(loro::ExportMode::all_updates())
            .expect("an export"),
    )
    .expect("an import");
    let _ = replay(&doc, &history, HistoryStep::Undo);
    assert_eq!(read(&doc, "a"), Some(LoroValue::I64(9)));
}

/// `UNDO-026`: the undo of a creation keeps a container a peer wrote inside.
/// So the redo writes nothing of the peer under this peer (audit `W411`).
#[test]
fn an_undo_of_a_creation_keeps_a_container_a_peer_wrote_inside() {
    let doc = LoroDoc::new();
    doc.set_peer_id(1).expect("a peer");
    let history = UndoHistory::watch(&doc, &[], None);
    history.seal();
    let nested = doc
        .get_map("m")
        .insert_container("note", loro::LoroMap::new())
        .expect("a nested map");
    nested.insert("title", "mine").expect("a write");
    doc.commit();
    let peer = LoroDoc::new();
    peer.set_peer_id(2).expect("a peer");
    sync(&doc, &peer);
    let Some(loro::ValueOrContainer::Container(loro::Container::Map(theirs))) =
        peer.get_map("m").get("note")
    else {
        panic!("the nested map reached the peer");
    };
    theirs.insert("body", "theirs").expect("a write");
    peer.commit();
    sync(&peer, &doc);
    let _ = replay(&doc, &history, HistoryStep::Undo);
    let Some(loro::ValueOrContainer::Container(loro::Container::Map(kept))) =
        doc.get_map("m").get("note")
    else {
        panic!("the container the peer wrote inside stays");
    };
    assert_eq!(kept.get_last_editor("body"), Some(2));
    let _ = replay(&doc, &history, HistoryStep::Redo);
    assert_eq!(kept.get_last_editor("body"), Some(2));
    assert_eq!(doc.get_map("m").len(), 1);
}

/// `UNDO-026`: the undo of a creation still removes a container this peer
/// alone wrote.
#[test]
fn an_undo_of_a_creation_removes_a_container_of_this_peer_alone() {
    let doc = LoroDoc::new();
    doc.set_peer_id(1).expect("a peer");
    let history = UndoHistory::watch(&doc, &[], None);
    history.seal();
    let nested = doc
        .get_map("m")
        .insert_container("note", loro::LoroMap::new())
        .expect("a nested map");
    nested.insert("title", "mine").expect("a write");
    doc.commit();
    let _ = replay(&doc, &history, HistoryStep::Undo);
    assert!(doc.get_map("m").get("note").is_none());
}

#[test]
fn a_skipped_origin_records_no_step() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[CommitOrigin::Comment], None);
    doc.get_map("m").insert("a", 1).expect("a write");
    doc.set_next_commit_origin(CommitOrigin::Comment.as_str());
    doc.commit();
    assert_eq!(history.can_undo(), Availability::Disabled);
}

/// Sync `from` into `to`: every update `to` lacks.
fn sync(from: &LoroDoc, to: &LoroDoc) {
    to.import(
        &from
            .export(loro::ExportMode::all_updates())
            .expect("an export"),
    )
    .expect("an import");
}

/// A nested map deleted, then undone, comes back by value under its key,
/// its text with it; a later step on it still reaches it.
#[test]
fn a_deleted_nested_map_comes_back_by_value() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    history.seal();
    let element = doc
        .get_map("elements")
        .insert_container("e", loro::LoroMap::new())
        .expect("a nested map");
    element.insert("x", 1).expect("a write");
    let body = element
        .insert_container("text", loro::LoroText::new())
        .expect("a nested text");
    body.insert(0, "hi").expect("a text write");
    doc.commit();
    history.seal();
    element.insert("x", 2).expect("a move");
    doc.commit();
    history.seal();
    doc.get_map("elements").delete("e").expect("a delete");
    doc.commit();
    let _ = replay(&doc, &history, HistoryStep::Undo);
    assert_eq!(element_of(&doc), Some((2, "hi".to_owned())));
    let _ = replay(&doc, &history, HistoryStep::Undo);
    assert_eq!(element_of(&doc), Some((1, "hi".to_owned())));
    let _ = replay(&doc, &history, HistoryStep::Undo);
    assert_eq!(element_of(&doc), None);
    for _ in 0..3 {
        let _ = replay(&doc, &history, HistoryStep::Redo);
    }
    assert_eq!(element_of(&doc), None);
    let _ = replay(&doc, &history, HistoryStep::Undo);
    assert_eq!(element_of(&doc), Some((2, "hi".to_owned())));
}

/// A map created again twice keeps one chain of identities: a step
/// recorded against its second identity still reaches its third.
#[test]
fn a_map_created_again_twice_is_still_reached() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    let elements = doc.get_map("elements");
    history.seal();
    let element = elements
        .insert_container("e", loro::LoroMap::new())
        .expect("a nested map");
    element.insert("x", 1).expect("a write");
    element
        .insert_container("text", loro::LoroText::new())
        .expect("a nested text")
        .insert(0, "hi")
        .expect("a text write");
    doc.commit();
    history.seal();
    elements.delete("e").expect("a delete");
    doc.commit();
    let _ = replay(&doc, &history, HistoryStep::Undo);
    let Some(loro::ValueOrContainer::Container(loro::Container::Map(again))) = elements.get("e")
    else {
        panic!("the undo puts the map back");
    };
    history.seal();
    again.insert("x", 2).expect("a move");
    doc.commit();
    for step in [HistoryStep::Undo, HistoryStep::Undo] {
        let _ = replay(&doc, &history, step);
    }
    assert_eq!(element_of(&doc), None);
    for step in [HistoryStep::Redo, HistoryStep::Redo] {
        let _ = replay(&doc, &history, step);
    }
    assert_eq!(element_of(&doc), Some((2, "hi".to_owned())));
}

/// The `x` and the text of the element `e`, `None` when it is absent.
fn element_of(doc: &LoroDoc) -> Option<(i64, String)> {
    let loro::ValueOrContainer::Container(loro::Container::Map(element)) =
        doc.get_map("elements").get("e")?
    else {
        return None;
    };
    let x = element.get("x")?.into_value().ok()?.into_i64().ok()?;
    let loro::ValueOrContainer::Container(loro::Container::Text(text)) = element.get("text")?
    else {
        return None;
    };
    Some((x, text.to_string()))
}

/// `UNDO-017`: a map pushed into a list that the same commit created
/// rides the creation of the list. The commit is one step. Its undo takes
/// the whole entry out, and its redo writes it back by value.
#[test]
fn a_map_pushed_into_a_list_its_commit_created_is_one_step() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    write(&doc, &history, "before", 1);
    history.seal();
    let entry = doc
        .get_map("elements")
        .insert_container("e", loro::LoroMap::new())
        .expect("a nested map");
    entry.insert("x", 1).expect("a write");
    let list = entry
        .insert_container("replies", loro::LoroList::new())
        .expect("a nested list");
    let reply = list
        .push_container(loro::LoroMap::new())
        .expect("a map in the list");
    reply.insert("id", 7).expect("a key of the reply");
    reply
        .insert_container("text", loro::LoroText::new())
        .expect("a nested text")
        .insert(0, "hi")
        .expect("a text write");
    doc.commit();
    assert_eq!(history.depth().get(), 2, "the commit cleared the history");
    assert_eq!(replay(&doc, &history, HistoryStep::Undo), Replayed::Step);
    assert!(doc.get_map("elements").get("e").is_none());
    assert_eq!(read(&doc, "before"), Some(LoroValue::I64(1)));
    assert_eq!(replay(&doc, &history, HistoryStep::Redo), Replayed::Step);
    assert_eq!(reply_text_of(&doc).as_deref(), Some("hi"));
    assert_eq!(reply_id_of(&doc), Some(7));
}

/// `UNDO-017`, the frame: a map pushed into a list an earlier commit
/// created still ends the history. No step can replay it.
#[test]
fn a_map_pushed_into_an_older_list_clears_the_history() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    let list = doc
        .get_map("elements")
        .insert_container("replies", loro::LoroList::new())
        .expect("a nested list");
    doc.commit();
    write(&doc, &history, "before", 1);
    history.seal();
    let _ = list
        .push_container(loro::LoroMap::new())
        .expect("a map in the list");
    doc.commit();
    assert_eq!(history.can_undo(), Availability::Disabled);
}

/// The first reply of the element `e`, `None` when absent.
fn first_reply_of(doc: &LoroDoc) -> Option<loro::LoroMap> {
    let loro::ValueOrContainer::Container(loro::Container::Map(entry)) =
        doc.get_map("elements").get("e")?
    else {
        return None;
    };
    let loro::ValueOrContainer::Container(loro::Container::List(list)) = entry.get("replies")?
    else {
        return None;
    };
    match list.get(0)? {
        loro::ValueOrContainer::Container(loro::Container::Map(reply)) => Some(reply),
        _ => None,
    }
}

/// The `id` key of the first reply of the element `e`.
fn reply_id_of(doc: &LoroDoc) -> Option<i64> {
    first_reply_of(doc)?
        .get("id")?
        .into_value()
        .ok()?
        .into_i64()
        .ok()
}

/// The text of the first reply of the element `e`, `None` when absent.
fn reply_text_of(doc: &LoroDoc) -> Option<String> {
    let reply = first_reply_of(doc)?;
    let loro::ValueOrContainer::Container(loro::Container::Text(text)) = reply.get("text")? else {
        return None;
    };
    Some(text.to_string())
}

/// An undo never raises a nested map a peer deleted: the undo of a move on
/// it writes nothing.
#[test]
fn an_undo_leaves_a_map_a_peer_deleted_deleted() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    let element = doc
        .get_map("elements")
        .insert_container("e", loro::LoroMap::new())
        .expect("a nested map");
    element.insert("x", 1).expect("a write");
    doc.commit();
    history.seal();
    element.insert("x", 2).expect("a move");
    doc.commit();
    let peer = LoroDoc::new();
    sync(&doc, &peer);
    peer.get_map("elements").delete("e").expect("a peer delete");
    peer.commit();
    sync(&peer, &doc);
    let before = doc.oplog_vv();
    assert_eq!(replay(&doc, &history, HistoryStep::Undo), Replayed::Step);
    assert_eq!(doc.oplog_vv(), before, "the undo wrote into a deleted map");
    assert!(doc.get_map("elements").get("e").is_none());
}

/// An undo of typing takes out this peer's characters alone, wherever a
/// peer's typing moved them; a redo puts them back.
#[test]
fn an_undo_of_typing_keeps_a_peer_s_characters() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    let text = doc.get_text("t");
    text.insert(0, "ac").expect("a seed");
    doc.commit();
    history.seal();
    text.insert(1, "XY").expect("typing");
    doc.commit();
    let peer = LoroDoc::new();
    sync(&doc, &peer);
    peer.get_text("t")
        .insert(0, "P")
        .expect("a peer types before");
    peer.get_text("t")
        .insert(5, "Q")
        .expect("a peer types after");
    peer.commit();
    sync(&peer, &doc);
    assert_eq!(text.to_string(), "PaXYcQ");
    let _ = replay(&doc, &history, HistoryStep::Undo);
    assert_eq!(text.to_string(), "PacQ");
    let _ = replay(&doc, &history, HistoryStep::Redo);
    assert_eq!(text.to_string(), "PaXYcQ");
}

/// `UNDO-020`: a redo of typing puts the characters back with the marks
/// they held when the undo took them out, a peer's mark included. The
/// step keeps no copy of them, so the undo reads them from the text.
#[test]
fn a_redo_of_typing_keeps_a_mark_a_peer_set() {
    let style = Some(loro::StyleConfig {
        expand: loro::ExpandType::None,
    });
    let doc = LoroDoc::new();
    doc.config_default_text_style(style);
    let history = UndoHistory::watch(&doc, &[], None);
    let text = doc.get_text("t");
    text.insert(0, "ac").expect("a seed");
    doc.commit();
    history.seal();
    text.insert(1, "XY").expect("typing");
    doc.commit();
    let peer = LoroDoc::new();
    peer.config_default_text_style(style);
    sync(&doc, &peer);
    peer.get_text("t")
        .mark(1..3, "b", true)
        .expect("a peer marks");
    peer.commit();
    sync(&peer, &doc);
    let _ = replay(&doc, &history, HistoryStep::Undo);
    assert_eq!(text.to_string(), "ac");
    let _ = replay(&doc, &history, HistoryStep::Redo);
    assert_eq!(text.to_string(), "aXYc");
    let marked: Vec<String> = text
        .to_delta()
        .into_iter()
        .filter_map(|item| match item {
            loro::TextDelta::Insert { insert, attributes }
                if attributes
                    .as_ref()
                    .is_some_and(|marks| marks.get("b") == Some(&LoroValue::Bool(true))) =>
            {
                Some(insert)
            }
            _ => None,
        })
        .collect();
    assert_eq!(marked, vec!["XY".to_owned()]);
}

/// `UNDO-018`: an undo of typing leaves the characters alone when a peer
/// replaced one of them since. The two ends still stand, and the count
/// still holds.
#[test]
fn an_undo_of_typing_leaves_what_a_peer_replaced_inside() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    let text = doc.get_text("t");
    text.insert(0, "ac").expect("a seed");
    doc.commit();
    history.seal();
    text.insert(1, "XYZ").expect("typing");
    doc.commit();
    let peer = LoroDoc::new();
    sync(&doc, &peer);
    let theirs = peer.get_text("t");
    theirs.delete(2, 1).expect("a peer takes Y out");
    theirs.insert(2, "W").expect("a peer types W");
    peer.commit();
    sync(&peer, &doc);
    assert_eq!(text.to_string(), "aXWZc");
    let _ = replay(&doc, &history, HistoryStep::Undo);
    assert_eq!(text.to_string(), "aXWZc");
}

/// Two keys typed at one place, undone twice and redone twice, come back
/// in their order. The second key's neighbour went with the first undo
/// and came back under a new identity, so its cursor names a dead
/// character.
#[test]
fn two_keys_at_one_place_redo_in_their_order() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    let text = doc.get_text("t");
    for key in ["h", "a"] {
        history.seal();
        text.insert(0, key).expect("a key");
        doc.commit();
    }
    for step in [HistoryStep::Undo, HistoryStep::Undo] {
        let _ = replay(&doc, &history, step);
    }
    assert_eq!(text.to_string(), "");
    for step in [HistoryStep::Redo, HistoryStep::Redo] {
        let _ = replay(&doc, &history, step);
    }
    assert_eq!(text.to_string(), "ah");
}

/// An undo of a deletion puts the characters back with their marks.
#[test]
fn an_undone_deletion_puts_the_marks_back() {
    let doc = LoroDoc::new();
    doc.config_default_text_style(Some(loro::StyleConfig {
        expand: loro::ExpandType::After,
    }));
    let history = UndoHistory::watch(&doc, &[], None);
    let text = doc.get_text("t");
    text.insert(0, "abcd").expect("a seed");
    text.mark(1..3, "b", true).expect("a mark");
    doc.commit();
    history.seal();
    text.delete(1, 2).expect("a delete");
    doc.commit();
    let _ = replay(&doc, &history, HistoryStep::Undo);
    assert_eq!(text.to_string(), "abcd");
    assert_eq!(
        text.slice_delta(0, 4, loro::cursor::PosType::Unicode)
            .expect("a delta")
            .len(),
        3,
        "the restored run is marked apart from its neighbours"
    );
    let _ = replay(&doc, &history, HistoryStep::Redo);
    assert_eq!(text.to_string(), "ad");
}

/// An undo of a tree node's creation hides the node; its redo shows the
/// same node again.
#[test]
fn an_undone_node_creation_hides_the_same_node() {
    let doc = LoroDoc::new();
    let tree = doc.get_tree("blocks");
    tree.enable_fractional_index(0);
    let history = UndoHistory::watch(
        &doc,
        &[],
        Some(super::Hide {
            key: loro::InternalString::from("gone"),
            value: |_| loro::LoroValue::Bool(true),
            body: |_| None,
        }),
    );
    history.seal();
    let node = tree.create(None).expect("a node");
    tree.get_meta(node)
        .expect("a meta")
        .insert("t", 1)
        .expect("a field");
    doc.commit();
    let _ = replay(&doc, &history, HistoryStep::Undo);
    let meta = tree.get_meta(node).expect("a meta");
    assert!(meta.get("gone").is_some());
    assert!(meta.get("t").is_some(), "a hidden node keeps its fields");
    let _ = replay(&doc, &history, HistoryStep::Redo);
    assert!(tree.get_meta(node).expect("a meta").get("gone").is_none());
    assert_eq!(tree.roots(), vec![node]);
}

/// The writes of the step on top of the past, by kind: maps, lists,
/// texts and trees.
fn kept(history: &UndoHistory) -> [usize; 4] {
    let held = history.held();
    let chunks = held
        .history
        .past
        .last()
        .map_or(&[][..], |step| &step.chunks);
    chunks.iter().fold([0; 4], |[m, l, t, r], chunk| {
        [
            m + chunk.maps.len(),
            l + chunk.lists.len(),
            t + chunk.texts.len(),
            r + chunk.trees.len(),
        ]
    })
}

/// `UNDO-022`: a map and a text created in one commit with their content
/// leave one write in the step, the key that holds the map. The undo
/// takes both out, and the redo writes them back with their content.
#[test]
fn a_step_keeps_no_write_into_a_container_its_commit_created() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    history.seal();
    let element = doc
        .get_map("elements")
        .insert_container("e", loro::LoroMap::new())
        .expect("a nested map");
    element.insert("x", 1).expect("a write");
    let body = element
        .insert_container("text", loro::LoroText::new())
        .expect("a nested text");
    body.insert(0, "hi").expect("a text write");
    doc.commit();
    assert_eq!(kept(&history), [1, 0, 0, 0]);
    let _ = replay(&doc, &history, HistoryStep::Undo);
    assert_eq!(element_of(&doc), None);
    let _ = replay(&doc, &history, HistoryStep::Redo);
    assert_eq!(element_of(&doc), Some((1, "hi".to_owned())));
}

/// The body text of node `node`, a root container outside its map.
fn body_of(node: loro::TreeID) -> Option<loro::ContainerID> {
    Some(loro::ContainerID::new_root(
        &format!("body:{node}"),
        loro::ContainerType::Text,
    ))
}

/// `UNDO-023`: a node created with its body text in one commit leaves the
/// tree write alone in the step. The undo hides the node with its body,
/// and the redo shows both as they stood. A later edit of the body is a
/// step of its own, which an undo takes out.
#[test]
fn an_undone_node_creation_hides_its_body_with_it() {
    let doc = LoroDoc::new();
    let tree = doc.get_tree("blocks");
    tree.enable_fractional_index(0);
    let history = UndoHistory::watch(
        &doc,
        &[],
        Some(super::Hide {
            key: loro::InternalString::from("gone"),
            value: |_| loro::LoroValue::Bool(true),
            body: body_of,
        }),
    );
    history.seal();
    let node = tree.create(None).expect("a node");
    let body = doc.get_text(format!("body:{node}").as_str());
    body.insert(0, "hello").expect("a text write");
    doc.commit();
    assert_eq!(kept(&history), [0, 0, 0, 1]);
    history.seal();
    body.insert(5, "!").expect("a later edit");
    doc.commit();
    assert_eq!(kept(&history), [0, 0, 1, 0]);
    let _ = replay(&doc, &history, HistoryStep::Undo);
    assert_eq!(body.to_string(), "hello");
    let _ = replay(&doc, &history, HistoryStep::Undo);
    assert!(tree.get_meta(node).expect("a meta").get("gone").is_some());
    assert_eq!(body.to_string(), "hello", "a hidden node keeps its body");
    let _ = replay(&doc, &history, HistoryStep::Redo);
    assert!(tree.get_meta(node).expect("a meta").get("gone").is_none());
    let _ = replay(&doc, &history, HistoryStep::Redo);
    assert_eq!(body.to_string(), "hello!");
}

/// A closed step keeps no set of the containers it touched: only the
/// open step meets a peer's change.
#[test]
fn a_closed_step_forgets_what_it_touched() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    write(&doc, &history, "a", 1);
    let touched = |history: &UndoHistory| {
        history
            .held()
            .history
            .past
            .last()
            .map_or(0, |step| step.touched.len())
    };
    assert_eq!(touched(&history), 1);
    history.close();
    assert_eq!(touched(&history), 0);
}

/// A history of the roots alone ends at a write into a nested container.
#[test]
fn a_write_into_a_nested_container_ends_a_history_of_the_roots() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    write(&doc, &history, "a", 1);
    history.seal();
    let _ = doc
        .get_map("m")
        .insert_container("n", loro::LoroMap::new())
        .expect("a nested map");
    doc.commit();
    assert_eq!(history.can_undo(), Availability::Disabled);
}

/// With no marker named, a node's creation ends the history.
#[test]
fn a_node_creation_with_no_marker_ends_the_history() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    write(&doc, &history, "a", 1);
    history.seal();
    let _ = doc.get_tree("blocks").create(None).expect("a node");
    doc.commit();
    assert_eq!(history.can_undo(), Availability::Disabled);
}

#[test]
fn a_list_insert_undoes_and_redoes_in_place() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    let list = doc.get_movable_list("l");
    for v in ["x", "z"] {
        list.push(v).expect("a push");
    }
    doc.commit();
    history.seal();
    list.insert(1, "y").expect("an insert");
    doc.commit();
    let _ = replay(&doc, &history, HistoryStep::Undo);
    assert_eq!(strings(&list), ["x", "z"]);
    let _ = replay(&doc, &history, HistoryStep::Redo);
    assert_eq!(strings(&list), ["x", "y", "z"]);
}

fn strings(list: &loro::LoroMovableList) -> Vec<String> {
    match list.get_value() {
        LoroValue::List(items) => items
            .iter()
            .filter_map(|v| v.as_string().map(|s| s.to_string()))
            .collect(),
        _ => Vec::new(),
    }
}

/// `UNDO-027`, `UNDO-029`, audit `W409`: a peer nests ten thousand maps, then deletes
/// the top one. The receiver takes both imports on a small stack: a step no
/// journal records copies nothing. A local delete of the same tree records
/// its step down to the depth bound, on the same stack. Its undo puts the
/// top map back.
#[test]
fn a_tree_a_peer_nests_deep_is_removed_on_a_small_stack() {
    let peer = LoroDoc::new();
    let mut parent = peer
        .get_map("m")
        .insert_container("top", loro::LoroMap::new())
        .expect("a map");
    for _ in 0..10_000 {
        parent = parent
            .insert_container("k", loro::LoroMap::new())
            .expect("a nested map");
    }
    peer.commit();
    let nested = peer
        .export(loro::ExportMode::all_updates())
        .expect("the nesting");
    peer.get_map("m").delete("top").expect("a delete");
    peer.commit();
    let removed = peer
        .export(loro::ExportMode::all_updates())
        .expect("the delete");

    let worker = std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(move || {
            let doc = LoroDoc::new();
            let history = UndoHistory::watch(&doc, &[], None);
            doc.import(&nested).expect("the nesting imports");
            doc.import(&removed).expect("the delete imports");
            let gone = read(&doc, "top").is_none();

            let local = LoroDoc::new();
            let history_local = UndoHistory::watch(&local, &[], None);
            local.import(&nested).expect("the nesting imports");
            history_local.seal();
            local.get_map("m").delete("top").expect("a local delete");
            local.commit();
            let undone = replay(&local, &history_local, HistoryStep::Undo) == Replayed::Step;
            let back = local.get_map("m").get("top").is_some();
            drop(history);
            (gone, undone, back)
        })
        .expect("a thread");
    assert_eq!(
        worker.join().expect("no stack overflow"),
        (true, true, true)
    );
}

/// A map deleted with three containers nobody wrote into comes back with
/// them, and each takes a write (`UNDO-031`).
#[test]
fn an_undone_delete_brings_back_an_empty_nested_container() {
    let doc = LoroDoc::new();
    let history = UndoHistory::watch(&doc, &[], None);
    let root = doc.get_map("root");
    let map = root
        .insert_container("held", LoroMap::new())
        .expect("a map");
    map.insert_container("map", LoroMap::new()).expect("a map");
    map.insert_container("list", loro::LoroList::new())
        .expect("a list");
    map.insert_container("text", loro::LoroText::new())
        .expect("a text");
    doc.commit();
    root.delete("held").expect("the delete");
    doc.commit();
    replay(&doc, &history, HistoryStep::Undo);
    let held = |key: &str| match root.get("held")? {
        loro::ValueOrContainer::Container(Container::Map(map)) => match map.get(key)? {
            loro::ValueOrContainer::Container(container) => Some(container),
            loro::ValueOrContainer::Value(_) => None,
        },
        _ => None,
    };
    match held("map") {
        Some(Container::Map(map)) => map.insert("key", 1).expect("a write"),
        other => panic!("a map, not {other:?}"),
    }
    match held("list") {
        Some(Container::List(list)) => list.push(1).expect("a write"),
        other => panic!("a list, not {other:?}"),
    }
    match held("text") {
        Some(Container::Text(text)) => text.insert(0, "a").expect("a write"),
        other => panic!("a text, not {other:?}"),
    }
}
