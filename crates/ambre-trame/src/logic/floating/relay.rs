//! The Sync worker and the converter thread of a test, in place.

use std::cell::RefCell;

use ambre_bus::{MediaRequest, RestEvent};
use ambre_core::id::{Document, Id};
use ambre_core::{ContentHash, MediaBytes, Payload, Validated};

use super::media::tests::address;
use crate::logic::{TrameOutcome, TrameState};
use crate::{TrameCommand, TrameEvent};

thread_local! {
    /// The files the workbooks of one test share, as those of one document do.
    static SHARED: RefCell<Relay> = RefCell::default();
}

/// The files of a relay, by their addresses. One file has one address.
#[derive(Default)]
pub(in crate::logic) struct Relay(
    pub(in crate::logic) Vec<(Validated<ContentHash>, Payload<MediaBytes>)>,
);

impl Relay {
    /// Answer each request of `state` until it asks for none, and gather what
    /// it says.
    pub(in crate::logic) fn serve(&mut self, state: &mut TrameState) -> Vec<TrameEvent> {
        let mut told = Vec::new();
        loop {
            let asked = state.take_media_requests();
            if asked.is_empty() {
                return told;
            }
            for request in asked {
                let id = request.id();
                let landed = state.handle_media_answer(id, self.answer(request));
                told.extend(landed.expect("the workbook asked for it").display);
            }
        }
    }

    fn answer(&mut self, request: MediaRequest) -> Option<RestEvent> {
        let document_id = Id::<Document>::from_bytes([7; 16]);
        match request {
            MediaRequest::Upload { data, .. } => {
                let held = self.0.iter().position(|(_, file)| *file == data);
                let at = held.unwrap_or(self.0.len());
                let digit = char::from_digit(at as u32 + 1, 16).expect("few files");
                let content_hash = address(digit);
                if held.is_none() {
                    self.0.push((content_hash.clone(), data));
                }
                Some(RestEvent::MediaUploaded {
                    document_id,
                    content_hash,
                })
            }
            MediaRequest::Download { content_hash, .. } => {
                let held = self.0.iter().find(|(address, _)| *address == content_hash);
                held.map(|(_, data)| RestEvent::MediaDownloaded {
                    document_id,
                    content_hash,
                    data: data.clone(),
                })
            }
        }
    }
}

impl TrameState {
    /// [`Self::handle_conversion`], then the picture files and the file
    /// conversions it owes, run in place through `converter` as the threads
    /// run them.
    pub(crate) fn convert_in_place(
        &mut self,
        cmd: TrameCommand,
        converter: &ambre_convert::Converter,
    ) -> TrameOutcome {
        let mut outcome = self.handle_conversion(cmd);
        loop {
            let served = SHARED.with_borrow_mut(|relay| relay.serve(self));
            outcome.display.extend(served);
            let asked = self.take_file_requests();
            if asked.is_empty() {
                return outcome;
            }
            for (ticket, conversion) in asked {
                let answer = converter.convert(&conversion);
                if let Some(next) = self.handle_file_converted(ticket, answer) {
                    outcome.display.extend(next.display);
                    outcome.update = next.update.or(outcome.update);
                }
            }
        }
    }
}
