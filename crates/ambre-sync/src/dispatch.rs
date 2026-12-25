//! The way in from the Logic thread: each [`SyncCommand`] reaches its
//! handler from here, and each relayed request with it.

use super::*;

impl SyncState {
    pub fn handle_command(&mut self, cmd: SyncCommand) {
        self.dispatch_command(cmd);
        self.settle_census();
    }

    /// Acts on one command of the Logic thread.
    fn dispatch_command(&mut self, cmd: SyncCommand) {
        match cmd {
            // -- Service plane: the relayed request/response family ------------
            SyncCommand::Rest { id, cmd } => self.handle_rest(id, cmd),

            // -- Document sync session (control) -------------------------------
            SyncCommand::OpenDocument {
                document_id,
                doc_type,
                meta,
            } => {
                match meta {
                    Some(meta) => self.channel_metas.insert(document_id, meta),
                    None => self.channel_metas.remove(&document_id),
                };
                // The Logic thread claims a document a census opened: its
                // open now reaches the Logic thread (`SYNC-312`).
                self.census_docs.remove(&document_id);
                self.handle_open_document(document_id, doc_type);
            }
            SyncCommand::PinInviter {
                document_id,
                inviter,
            } => {
                self.pinned_inviters.insert(document_id, inviter);
            }
            SyncCommand::KeepLog { document_id, kept } => self.hold_kept_log(document_id, kept),
            SyncCommand::PinMurmureInviter { inviter } => {
                self.murmure_roots.insert(inviter);
            }
            SyncCommand::CloseDocument { document_id } => {
                // A space closed before the relay held it creates no channel.
                self.refuse_creations(document_id);
                // An invite that waited for the creation is refused, never
                // dropped in silence (`SYNC-247`).
                self.flush_pending_invites(
                    document_id,
                    Some(&http::Failed::local(
                        ambre_core::LocalFailure::DocumentNotOpen,
                    )),
                );
                self.handle_close_document(document_id);
            }
            SyncCommand::ReleaseDocument {
                document_id,
                applied_seq,
            } => self.handle_release_document(document_id, applied_seq),
            SyncCommand::DropCapped { document_id } => self.drop_capped(document_id),
            SyncCommand::SendUpdate {
                document_id,
                payload,
                summary,
            } => {
                crate::log::info!(
                    "[Sync] received SendUpdate doc={document_id} delta_size={}",
                    payload.len().get()
                );
                self.send_summarized_update(document_id, payload, summary);
            }
            SyncCommand::SendUnsent {
                document_id,
                payload,
                nonce,
            } => self.handle_send_unsent(document_id, payload, nonce),
            SyncCommand::SendSnapshot {
                document_id,
                payload,
                covered_seq,
            } => {
                self.handle_send_snapshot(document_id, payload, covered_seq);
            }
            SyncCommand::SnapshotVerdict {
                document_id,
                snapshot_id,
                purpose,
                verdict,
            } => {
                if let Some(vouch) =
                    self.handle_snapshot_verdict(document_id, snapshot_id, purpose, verdict)
                {
                    self.post_snapshot_vouch(document_id, snapshot_id, vouch);
                }
            }
            SyncCommand::SendEphemeral {
                document_id,
                payload,
            } => {
                self.handle_send_ephemeral(document_id, payload);
            }
            SyncCommand::Reconnect { document_id } => self.handle_reconnect(document_id),

            // -- Channel sync session (control) --------------------------------
            SyncCommand::OpenChannel {
                channel_id,
                listed_in,
                catalogue_key,
            } => {
                match listed_in {
                    Some(space_id) => self.listed_channels.insert(channel_id, space_id),
                    None => self.listed_channels.remove(&channel_id),
                };
                self.pin_catalogue(channel_id, listed_in.zip(catalogue_key.as_ref()));
                self.handle_open_channel(channel_id, listed_in);
            }
            SyncCommand::MarkChannelListed {
                channel_id,
                space_id,
                catalogue_key,
            } => {
                self.pin_catalogue(channel_id, Some((space_id, &catalogue_key)));
                self.mark_channel_listed(channel_id, space_id);
            }
            SyncCommand::RotateSpace { space_id, channels } => {
                self.handle_rotate_space(space_id, channels);
            }
            SyncCommand::MarkRead { live, finals } => self.handle_mark_read(&live, finals),
            SyncCommand::MoveReadCursors { cursors } => self.handle_move_read_cursors(cursors),
            SyncCommand::MarkThreadRead { thread } => self.handle_mark_thread_read(thread),
            SyncCommand::MarkAllRead => self.handle_mark_all_read(),
            SyncCommand::FetchActivity => self.handle_fetch_activity(),
            SyncCommand::FetchConverter { family } => self.handle_fetch_converter(family),
            // A public channel seals its key under the space key, which the
            // relay must hold first. A creation sent while the space is still
            // on its way waits for it (`SYNC-189`).
            cmd @ SyncCommand::CreateChannel {
                space_id,
                visibility: ambre_core::Visibility::Public,
                ..
            } if self.space_on_its_way(space_id) => {
                self.held_creations
                    .entry(space_id.document_id())
                    .or_default()
                    .push(cmd);
            }
            SyncCommand::CreateChannel {
                channel_id,
                space_id,
                meta,
                segment,
                visibility,
                name,
            } => {
                if visibility == ambre_core::Visibility::Public {
                    self.creating_public
                        .insert(channel_id, (meta.document_id(), space_id));
                }
                self.handle_create_channel(channel_id, space_id, (meta, segment), visibility, name)
            }
            SyncCommand::NameChannel { meta, name } => self.handle_name_channel(meta, name),
            SyncCommand::JoinChannel {
                channel_id,
                space_id,
                key,
            } => self.handle_join_channel(channel_id, space_id, &key),
            SyncCommand::CloseSegment {
                channel_id,
                meta,
                closing,
                successor,
            } => self.handle_close_segment(channel_id, meta, closing, successor),
            SyncCommand::CreateAmendments {
                channel_id,
                meta,
                segment,
                amendments,
            } => self.handle_create_amendments(channel_id, meta, segment, amendments),
            SyncCommand::CreateThread {
                channel_id,
                meta,
                segment,
                root,
                thread,
            } => self.handle_create_thread(channel_id, meta, segment, root, thread),
            SyncCommand::FreshenReceipt {
                channel_id,
                segment,
                root,
                thread,
                receipts,
            } => self.handle_freshen_receipt(channel_id, segment, root, thread, receipts),
            SyncCommand::CheckPeers {
                document_id,
                entries,
            } => self.check_peers(document_id, entries),
            SyncCommand::CheckThread {
                channel_id,
                root,
                thread,
                receipts,
            } => {
                // The verdict reads the pinned link key alone. Logic imported
                // the delta, and shows the thread once it is vouched
                // (`SYNC-372`).
                if crate::erasure::linked(channel_id, thread, &receipts) {
                    self.send_to_logic(LogicEvent::ThreadVouched {
                        channel_id,
                        root,
                        thread,
                    });
                }
            }
            SyncCommand::TakeFinalizeLease {
                channel_id,
                segment,
            } => self.handle_take_finalize_lease(channel_id, segment),
            SyncCommand::FinalizeSegment {
                channel_id,
                segment,
                lease,
                horizon,
                payload,
            } => self.handle_finalize_segment(channel_id, segment, lease, horizon, &payload),
            SyncCommand::TakeFoldLease {
                channel_id,
                segment,
            } => self.handle_take_fold_lease(channel_id, segment),
            SyncCommand::FoldSegment {
                channel_id,
                segment,
                lease,
                horizon,
                amendments_seq,
                payload,
            } => {
                let reach = fold::FoldReach {
                    lease,
                    amendments_seq,
                };
                self.handle_fold_segment(channel_id, segment, reach, horizon, &payload);
            }
            SyncCommand::WatchSegment { segment, meta } => self.handle_watch_segment(segment, meta),
            SyncCommand::WatchThread {
                thread,
                meta,
                after,
            } => self.handle_watch_thread(thread, meta, after),
            SyncCommand::WatchChannel {
                channel_id,
                meta,
                meta_last,
                documents,
            } => self.handle_watch_channel(channel_id, (meta, meta_last), &documents),
            SyncCommand::DeleteChannel {
                channel_id,
                catalogue,
            } => self.handle_delete_channel(channel_id, catalogue),
            SyncCommand::LeaveChannel {
                channel_id,
                named,
                threads,
                receipts,
                erase,
            } => {
                let named = crate::census::Named {
                    documents: named,
                    threads,
                    receipts,
                    erase,
                };
                self.handle_leave_channel(channel_id, named);
            }
            SyncCommand::RevokeFromChannel {
                id,
                document_id,
                user_id,
                named,
                threads,
                receipts,
                erase,
            } => self.begin_removal(
                crate::census::Removal::Revoke {
                    id,
                    document_id,
                    user_id,
                },
                Some(crate::census::Named {
                    documents: named,
                    threads,
                    receipts,
                    erase,
                }),
            ),
            SyncCommand::CreateDirectMessage {
                channel_id,
                meta,
                segment,
                members,
            } => self.handle_create_direct_message(channel_id, (meta, segment), members),
            SyncCommand::ListSpaceChannels { space_id } => {
                self.handle_list_space_channels(space_id)
            }
            SyncCommand::ListMemberChannels => self.handle_list_member_channels(),
            SyncCommand::CreateSpace { space_id } => self.handle_create_space(space_id),

            // -- Calls -----------------------------------------------------------
            SyncCommand::JoinCall { call, channel } => {
                let target = call_client::CallTarget { call, channel };
                self.handle_join_call(target, call_client::Opening::Join);
            }
            SyncCommand::StartCall { call, channel } => {
                let target = call_client::CallTarget { call, channel };
                self.handle_join_call(target, call_client::Opening::Start);
            }
            SyncCommand::LeaveCall => self.leave_call(),
            SyncCommand::CallMeta { call, meta } => self.call_channel(call, meta),
            SyncCommand::AskCallRoster {
                call,
                channel,
                meta,
            } => self.ask_call_roster(call, channel, meta),
            SyncCommand::CallDescription(description) => {
                self.handle_call_description(description);
            }
            SyncCommand::ShareStarted => self.handle_share(ambre_protocol::SfuMsg::Share),
            SyncCommand::ShareStopped => self.handle_share(ambre_protocol::SfuMsg::ShareStopped),
            SyncCommand::ChooseVideos(choice) => self.handle_choose_videos(choice),

            // -- Flow control --------------------------------------------------
            SyncCommand::HoldInbound => self.hold_inbound(),
            SyncCommand::ReleaseInbound => self.release_inbound(),

            // -- Lifecycle -----------------------------------------------------
            SyncCommand::Shutdown => self.handle_logout(),
        }
    }

    /// Reply to a service request, echoing its [`Seq<Request>`].
    pub(super) fn reply(&self, id: Seq<Request>, evt: RestEvent) {
        self.send_to_logic(LogicEvent::Rest { id: Some(id), evt });
    }

    /// Announce the session `ready`, then the reclaim of its address when the
    /// relay named one (`CHROME-146`). The reclaim follows the session, so the
    /// page that shows it already shows the account.
    pub(super) fn announce_session(
        &self,
        id: Option<Seq<Request>>,
        ready: RestEvent,
        address: ambre_core::AddressStanding,
    ) {
        self.send_to_logic(LogicEvent::Rest { id, evt: ready });
        // The device names itself on its session (`SYNC-382`). A worker no
        // event loop runs reaches no relay.
        if self.event_tx.is_some() {
            self.handle_sessions(None, ambre_bus::SessionAsk::List);
        }
        if address == ambre_core::AddressStanding::Reclaimed {
            self.send_to_logic(LogicEvent::Rest {
                id: None,
                evt: RestEvent::AddressReclaimed,
            });
        }
    }

    /// Dispatch a relayed [`RestCommand`]. Most arms are placeholders today; the
    /// ones that already produce data answer via [`reply`](Self::reply).
    pub(super) fn handle_rest(&mut self, id: Seq<Request>, cmd: RestCommand) {
        match cmd {
            // -- Session -------------------------------------------------------
            RestCommand::Unlock { passphrase } => self.handle_unlock(id, passphrase),
            RestCommand::SetUpKeys { passphrase } => self.handle_set_up_keys(id, passphrase),
            RestCommand::DevLogin { username } => self.handle_dev_login(Some(id), username),
            RestCommand::ProviderSignIn { provider } => self.handle_provider_sign_in(id, provider),
            RestCommand::ProviderReturn {
                provider,
                code,
                state,
            } => self.handle_provider_return(id, provider, code, state),
            RestCommand::ChangePassphrase {
                current_passphrase,
                new_passphrase,
            } => {
                self.handle_change_passphrase(id, current_passphrase, new_passphrase);
            }
            RestCommand::RecoverAccount {
                recovery_words,
                new_passphrase,
            } => {
                self.handle_recover_account(id, recovery_words, new_passphrase);
            }
            // A local draw: no relay and no session takes part (`ZK-062`).
            RestCommand::OfferPassphrase => {
                self.reply(
                    id,
                    RestEvent::PassphraseOffered(ambre_crypto::offer::offer()),
                );
            }
            RestCommand::Logout => self.handle_sign_out(id),
            RestCommand::ResumeSession => self.handle_resume(id),

            // -- Document CRUD -------------------------------------------------
            RestCommand::ListDocuments => self.handle_list_documents(id),
            RestCommand::CreateDocument { doc_type, name } => {
                self.handle_create_document(id, doc_type, name);
            }
            RestCommand::DeleteDocument { document_id } => {
                self.handle_delete_document(id, document_id);
            }
            RestCommand::RenameDocument { document_id, name } => {
                self.handle_rename_document(id, document_id, name);
            }

            // -- Sharing -------------------------------------------------------
            RestCommand::FetchInviteeKey {
                document_id,
                invitee_email,
            } => {
                self.handle_fetch_invitee_key(id, document_id, invitee_email);
            }
            RestCommand::FetchMemberKey { user_id } => self.handle_fetch_member_key(id, user_id),
            // The instant stamps a notice Logic already wrote; Sync has no
            // use for it.
            RestCommand::InviteToDocument {
                document_id,
                invitee_email,
                invitee,
                role,
                expect_exchange_pub_key,
                now: _,
            } => {
                self.handle_invite_to_document(
                    id,
                    document_id,
                    invitee_email,
                    invitee,
                    role,
                    expect_exchange_pub_key,
                );
            }
            RestCommand::RevokeFromDocument {
                document_id,
                user_id,
            } => {
                self.handle_revoke_from_document(id, document_id, user_id);
            }
            RestCommand::LeaveDocument { document_id } => {
                self.handle_leave_document(id, document_id);
            }
            RestCommand::ListDocumentMembers { document_id } => {
                self.handle_list_document_members(Some(id), document_id);
            }
            RestCommand::UpdateDocumentMemberRole {
                document_id,
                user_id,
                role,
            } => {
                self.handle_update_document_member_role(id, document_id, user_id, role);
            }

            // -- Users ---------------------------------------------------------
            RestCommand::SearchUsers { query } => self.handle_search_users(id, query),

            // -- Avatar --------------------------------------------------------
            RestCommand::SetAvatar { file } => {
                self.handle_avatar(id, crate::avatar::AvatarAsk::Set(file));
            }
            RestCommand::RemoveAvatar => self.handle_avatar(id, crate::avatar::AvatarAsk::Remove),
            RestCommand::FetchAvatar { user_id } => {
                self.handle_avatar(id, crate::avatar::AvatarAsk::Fetch(user_id));
            }

            // -- Media ---------------------------------------------------------
            RestCommand::UploadMedia { document_id, data } => {
                self.handle_upload_media(id, document_id, data);
            }
            RestCommand::DownloadMedia {
                document_id,
                content_hash,
            } => {
                self.handle_download_media(id, document_id, content_hash);
            }
            RestCommand::EraseMedia {
                document_id,
                content_hash,
            } => {
                self.handle_erase_media(id, document_id, content_hash);
            }

            // -- The native file (`.ambre`) ------------------------------------
            RestCommand::SealDocFile {
                plaintext,
                passphrase,
            } => {
                self.handle_seal_doc_file(id, plaintext, passphrase);
            }
            RestCommand::OpenDocFile { sealed, passphrase } => {
                self.handle_open_doc_file(id, sealed, passphrase);
            }

            // -- The local store -----------------------------------------------
            RestCommand::SealLocalRow { place, plaintext } => {
                self.handle_seal_local_row(id, place, plaintext);
            }
            RestCommand::OpenLocalRows { rows } => self.handle_open_local_rows(id, rows),
            RestCommand::TagLocalRows { labels } => self.handle_tag_local_rows(id, &labels),

            // -- Direct message requests ---------------------------------------
            RestCommand::ListDirectRequests => self.handle_list_direct_requests(Some(id)),
            RestCommand::AnswerDirectRequest { channel_id, answer } => {
                self.handle_answer_direct_request(id, channel_id, answer);
            }

            // -- Push notifications (`ambre-spec-push.md`) ---------------------
            RestCommand::PushKey => self.handle_push_key(id),
            RestCommand::SubscribePush { endpoint } => self.handle_subscribe_push(id, endpoint),
            RestCommand::Sessions { ask } => self.handle_sessions(Some(id), ask),
            RestCommand::SetPushLevel { channel_id, level } => {
                self.handle_set_push_level(id, channel_id, level);
            }

            // -- Meetings ------------------------------------------------------
            RestCommand::CreateMeeting { name } => {
                crate::log::info!("Sync: CreateMeeting {name:?}")
            }
            RestCommand::JoinMeeting { meeting_id } => {
                crate::log::info!("Sync: JoinMeeting {meeting_id:?}");
            }
            RestCommand::LeaveMeeting { meeting_id } => {
                crate::log::info!("Sync: LeaveMeeting {meeting_id:?}");
            }
            RestCommand::EndMeeting { meeting_id } => {
                crate::log::info!("Sync: EndMeeting {meeting_id:?}");
            }
        }
    }
}

/// The tests of the commands the worker answers at once.
#[cfg(test)]
#[path = "dispatch_tests.rs"]
mod tests;
