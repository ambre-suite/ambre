//! The files of the messages: the answer to a fetch, the pictures shown, the
//! upload of a pick, and the press on a file chip.

use super::{ListOf, MurmureView, Repaint};
use crate::message::{Attachment, MurmureCommand, MurmureEvent};
use crate::message::{LogicCommand, UiEvent};
use crate::ui::list::ListRow;
use crate::ui::paint::Painted;
use crate::ui::uploads::{Unread, Uploaded, refused};
use crate::{MurmurePane, Region};
use ambre_bus::{Emoji, RestEvent};
use ambre_core::index::Pos;

impl MurmureView {
    /// Take the answer to an upload or a fetch of a file, and give back any
    /// other event. An upload answered joins its draft (`MURMURE-132`). A
    /// failed one adds nothing, and one warning names the file and the cause
    /// (`MURMURE-133`, `MURMURE-578`).
    pub(super) fn answer_file(&mut self, ev: UiEvent) -> Option<UiEvent> {
        if self.region == Region::Channel {
            let answers = match &ev {
                UiEvent::Rest {
                    id: Some(id),
                    evt: RestEvent::MediaUploaded { .. },
                }
                | UiEvent::ApiError { id: Some(id), .. } => Some(*id),
                _ => None,
            };
            let mut thread = self.thread_uploads.borrow_mut();
            if answers.is_some_and(|id| thread.asked.remove(&id)) {
                thread.answered.push(ev);
                return None;
            }
        }
        match ev {
            UiEvent::Rest {
                id: Some(id),
                evt:
                    RestEvent::MediaUploaded {
                        ref content_hash, ..
                    },
            } => {
                let upload = self.composer.uploads_mut().uploaded(id, content_hash);
                if upload.is_none() {
                    return Some(ev);
                }
            }
            UiEvent::Rest {
                id: Some(id),
                evt: RestEvent::MediaDownloaded { data, .. },
            } if self.fetching.borrow().contains_key(&id) => {
                if let Some(file) = self.fetching.borrow_mut().remove(&id) {
                    (self.reads.save_file)(&file, data);
                }
            }
            UiEvent::ApiError {
                id: Some(id),
                ref failure,
                ..
            } => {
                let upload = self.composer.uploads_mut().failed(id);
                let fetch = self.fetching.borrow_mut().remove(&id).is_some();
                if let Some(Uploaded::Failed { of, name }) = &upload {
                    // The message its author saw does not leave without it.
                    self.composer.stop_waiting(*of);
                    let reason = ambre_commands::failure::api(failure);
                    (self.reads.warn)(&refused(name, &reason));
                }
                if upload.is_none() && !fetch {
                    return Some(ev);
                }
            }
            UiEvent::Channel {
                event: MurmureEvent::Picture { media_ref, picture },
                ..
            } => {
                // Both regions repaint: either may show the picture.
                if self.pictures.borrow_mut().land(media_ref, picture) {
                    let mut lists = self.lists.borrow_mut();
                    lists.revision = lists.revision.next();
                }
            }
            // The face of a user's avatar, or its drop: both regions and the
            // call repaint, since each may show the user (`PROFILE-003`).
            UiEvent::Face { user_id, face } => {
                if self.faces.borrow_mut().land(user_id, face) {
                    let mut lists = self.lists.borrow_mut();
                    lists.revision = lists.revision.next();
                }
            }
            ev => return Some(ev),
        }
        self.dirty = Repaint::Due;
        None
    }

    /// A click on the chip `emoji` of the row `i`: the member's own reaction
    /// leaves (`MURMURE-096`), or theirs joins the others (`MURMURE-092`).
    /// Ask the relay for a file a click fell on. Its answer opens or saves
    /// it (`MURMURE-134`).
    pub(super) fn fetch_file(&self, pane: MurmurePane, file: Attachment) {
        let channel_id = match self.list_of(pane) {
            Some(ListOf::Channel(channel) | ListOf::Thread(channel, _)) => channel,
            None => return,
        };
        let id = ambre_bus::next_request();
        let media_ref = file.media_ref.clone();
        self.fetching.borrow_mut().insert(id, file);
        self.send(LogicCommand::Channel {
            channel_id,
            command: MurmureCommand::FetchFile { id, media_ref },
        });
    }

    /// Ask the Logic thread for each picture the paint drew and the shelf
    /// lacks, and note when the next frame is due. Only the previews painted
    /// are on screen, so only they are fetched and play (`MURMURE-131`).
    pub(super) fn show_pictures(&mut self, pane: MurmurePane, painted: &Painted) {
        self.next_frame = painted.next_frame;
        let channel_id = match self.list_of(pane) {
            Some(ListOf::Channel(channel) | ListOf::Thread(channel, _)) => channel,
            None => return,
        };
        let wanted: Vec<_> = {
            let mut shelf = self.pictures.borrow_mut();
            painted
                .pictures
                .iter()
                .filter(|media_ref| shelf.want(media_ref))
                .cloned()
                .collect()
        };
        for media_ref in wanted {
            self.send(LogicCommand::Channel {
                channel_id,
                command: MurmureCommand::ShowPicture { media_ref },
            });
        }
    }

    /// Ask the Logic thread to upload each file the page took for a draft of
    /// this region: a channel's, or a thread's (`MURMURE-856`). A file joins
    /// the draft shown when the member handed it over, whatever the region
    /// shows now (`MURMURE-928`). Each one goes under the channel's `meta`,
    /// so a reply's file is sealed as a message's is (`MURMURE-128`).
    pub(super) fn upload_files(&mut self) {
        // With no composer on screen, the files wait for one.
        if self.writes_in().is_none() {
            return;
        }
        for (of, file) in (self.reads.take_files)(self.region) {
            let channel_id = of.channel();
            let refusal = match &file.data {
                // An edit changes the text of a message alone (`MURMURE-929`).
                _ if self.composer.editing(of) => {
                    ambre_commands::tr!("an edit takes no file")
                }
                Err(Unread::TooLarge) => ambre_commands::tr!("it is larger than 100 MB"),
                Err(Unread::Refused) => ambre_commands::tr!("the browser could not read it"),
                Ok(_) => "",
            };
            let media_type = file.media_type();
            let Some(data) = file.data.ok().filter(|_| refusal.is_empty()) else {
                (self.reads.warn)(&refused(&file.name, refusal));
                continue;
            };
            let id = ambre_bus::next_request();
            let size = data.len();
            if !self
                .composer
                .uploads_mut()
                .begin(id, of, file.name, media_type, size)
            {
                continue;
            }
            if self.region == Region::Thread {
                self.thread_uploads.borrow_mut().asked.insert(id);
            }
            self.send(LogicCommand::Channel {
                channel_id,
                command: MurmureCommand::UploadFile { id, data },
            });
            self.dirty = Repaint::Due;
        }
    }

    pub(super) fn press_chip(&self, i: Pos<ListRow>, emoji: Emoji) {
        let (Some(me), Some(target)) = ((self.reads.me)(), self.target_of_row(i)) else {
            return;
        };
        let mine = {
            let pane = (self.reads.pane)();
            let lists = self.lists.borrow();
            let message = self
                .shown(&lists.conversations, pane)
                .and_then(|list| list.rows().get(i)?.message());
            message.is_some_and(|m| {
                m.reactions
                    .iter()
                    .any(|r| r.emoji == emoji && r.users.contains(&me))
            })
        };
        let (at, message) = (target.at, target.message);
        let command = if mine {
            MurmureCommand::Unreact { at, message, emoji }
        } else {
            MurmureCommand::React {
                at,
                message,
                emoji,
                now: self.now(),
            }
        };
        self.send(LogicCommand::Channel {
            channel_id: target.channel,
            command,
        });
    }
}
