//! The `Debug` of [`SyncCommand`], written once.
//!
//! A derive is inlined into `<&SyncCommand as Debug>::fmt`, so Main carried
//! two copies of its body. The written impl gives the derive's output and
//! stays out of line.

use crate::command::SyncCommand;

impl core::fmt::Debug for SyncCommand {
    #[inline(never)]
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Rest { id, cmd } => f
                .debug_struct("Rest")
                .field("id", id)
                .field("cmd", cmd)
                .finish(),
            Self::OpenDocument {
                document_id,
                doc_type,
                meta,
            } => f
                .debug_struct("OpenDocument")
                .field("document_id", document_id)
                .field("doc_type", doc_type)
                .field("meta", meta)
                .finish(),
            Self::PinInviter {
                document_id,
                inviter,
            } => f
                .debug_struct("PinInviter")
                .field("document_id", document_id)
                .field("inviter", inviter)
                .finish(),
            Self::AccountInviters { pins } => f
                .debug_struct("AccountInviters")
                .field("pins", pins)
                .finish(),
            Self::KeepLog { document_id, kept } => f
                .debug_struct("KeepLog")
                .field("document_id", document_id)
                .field("kept", kept)
                .finish(),
            Self::PinMurmureInviter { inviter } => f
                .debug_struct("PinMurmureInviter")
                .field("inviter", inviter)
                .finish(),
            Self::CloseDocument { document_id } => f
                .debug_struct("CloseDocument")
                .field("document_id", document_id)
                .finish(),
            Self::ReleaseDocument {
                document_id,
                applied_seq,
            } => f
                .debug_struct("ReleaseDocument")
                .field("document_id", document_id)
                .field("applied_seq", applied_seq)
                .finish(),
            Self::DropCapped { document_id } => f
                .debug_struct("DropCapped")
                .field("document_id", document_id)
                .finish(),
            Self::SendUpdate {
                document_id,
                payload,
                summary,
            } => f
                .debug_struct("SendUpdate")
                .field("document_id", document_id)
                .field("payload", payload)
                .field("summary", summary)
                .finish(),
            Self::SendUnsent {
                document_id,
                payload,
                nonce,
            } => f
                .debug_struct("SendUnsent")
                .field("document_id", document_id)
                .field("payload", payload)
                .field("nonce", nonce)
                .finish(),
            Self::SendSnapshot {
                document_id,
                payload,
                covered_seq,
            } => f
                .debug_struct("SendSnapshot")
                .field("document_id", document_id)
                .field("payload", payload)
                .field("covered_seq", covered_seq)
                .finish(),
            Self::SnapshotVerdict {
                document_id,
                snapshot_id,
                purpose,
                verdict,
            } => f
                .debug_struct("SnapshotVerdict")
                .field("document_id", document_id)
                .field("snapshot_id", snapshot_id)
                .field("purpose", purpose)
                .field("verdict", verdict)
                .finish(),
            Self::SendEphemeral {
                document_id,
                payload,
            } => f
                .debug_struct("SendEphemeral")
                .field("document_id", document_id)
                .field("payload", payload)
                .finish(),
            Self::Reconnect { document_id } => f
                .debug_struct("Reconnect")
                .field("document_id", document_id)
                .finish(),
            Self::OpenChannel {
                channel_id,
                listed_in,
                catalogue_key,
            } => f
                .debug_struct("OpenChannel")
                .field("channel_id", channel_id)
                .field("listed_in", listed_in)
                .field("catalogue_key", catalogue_key)
                .finish(),
            Self::MarkChannelListed {
                channel_id,
                space_id,
                catalogue_key,
            } => f
                .debug_struct("MarkChannelListed")
                .field("channel_id", channel_id)
                .field("space_id", space_id)
                .field("catalogue_key", catalogue_key)
                .finish(),
            Self::RotateSpace { space_id, channels } => f
                .debug_struct("RotateSpace")
                .field("space_id", space_id)
                .field("channels", channels)
                .finish(),
            Self::CreateChannel {
                channel_id,
                space_id,
                meta,
                segment,
                visibility,
                name,
            } => f
                .debug_struct("CreateChannel")
                .field("channel_id", channel_id)
                .field("space_id", space_id)
                .field("meta", meta)
                .field("segment", segment)
                .field("visibility", visibility)
                .field("name", name)
                .finish(),
            Self::NameChannel {
                meta,
                name,
                category,
            } => f
                .debug_struct("NameChannel")
                .field("meta", meta)
                .field("name", name)
                .field("category", category)
                .finish(),
            Self::CloseSegment {
                channel_id,
                meta,
                closing,
                successor,
            } => f
                .debug_struct("CloseSegment")
                .field("channel_id", channel_id)
                .field("meta", meta)
                .field("closing", closing)
                .field("successor", successor)
                .finish(),
            Self::CreateAmendments {
                channel_id,
                meta,
                segment,
                amendments,
            } => f
                .debug_struct("CreateAmendments")
                .field("channel_id", channel_id)
                .field("meta", meta)
                .field("segment", segment)
                .field("amendments", amendments)
                .finish(),
            Self::CreateThread {
                channel_id,
                meta,
                segment,
                root,
                thread,
            } => f
                .debug_struct("CreateThread")
                .field("channel_id", channel_id)
                .field("meta", meta)
                .field("segment", segment)
                .field("root", root)
                .field("thread", thread)
                .finish(),
            Self::FreshenReceipt {
                channel_id,
                segment,
                root,
                thread,
                receipts,
            } => f
                .debug_struct("FreshenReceipt")
                .field("channel_id", channel_id)
                .field("segment", segment)
                .field("root", root)
                .field("thread", thread)
                .field("receipts", receipts)
                .finish(),
            // The entries name sessions and their signatures: a count alone.
            Self::CheckPeers {
                document_id,
                entries,
            } => f
                .debug_struct("CheckPeers")
                .field("document_id", document_id)
                .field("entries", &entries.len())
                .finish(),
            Self::CheckThread {
                channel_id,
                root,
                thread,
                receipts,
            } => f
                .debug_struct("CheckThread")
                .field("channel_id", channel_id)
                .field("root", root)
                .field("thread", thread)
                .field("receipts", receipts)
                .finish(),
            Self::TakeFinalizeLease {
                channel_id,
                segment,
            } => f
                .debug_struct("TakeFinalizeLease")
                .field("channel_id", channel_id)
                .field("segment", segment)
                .finish(),
            Self::FinalizeSegment {
                channel_id,
                segment,
                lease,
                horizon,
                payload,
            } => f
                .debug_struct("FinalizeSegment")
                .field("channel_id", channel_id)
                .field("segment", segment)
                .field("lease", lease)
                .field("horizon", horizon)
                .field("payload", payload)
                .finish(),
            Self::TakeFoldLease {
                channel_id,
                segment,
            } => f
                .debug_struct("TakeFoldLease")
                .field("channel_id", channel_id)
                .field("segment", segment)
                .finish(),
            Self::FoldSegment {
                channel_id,
                segment,
                lease,
                horizon,
                amendments_seq,
                payload,
            } => f
                .debug_struct("FoldSegment")
                .field("channel_id", channel_id)
                .field("segment", segment)
                .field("lease", lease)
                .field("horizon", horizon)
                .field("amendments_seq", amendments_seq)
                .field("payload", payload)
                .finish(),
            Self::WatchSegment { segment, meta } => f
                .debug_struct("WatchSegment")
                .field("segment", segment)
                .field("meta", meta)
                .finish(),
            Self::WatchThread {
                thread,
                meta,
                after,
            } => f
                .debug_struct("WatchThread")
                .field("thread", thread)
                .field("meta", meta)
                .field("after", after)
                .finish(),
            Self::WatchChannel {
                channel_id,
                meta,
                meta_last,
                documents,
            } => f
                .debug_struct("WatchChannel")
                .field("channel_id", channel_id)
                .field("meta", meta)
                .field("meta_last", meta_last)
                .field("documents", documents)
                .finish(),
            Self::JoinChannel {
                channel_id,
                space_id,
                key,
            } => f
                .debug_struct("JoinChannel")
                .field("channel_id", channel_id)
                .field("space_id", space_id)
                .field("key", key)
                .finish(),
            Self::DeleteChannel {
                channel_id,
                catalogued,
            } => f
                .debug_struct("DeleteChannel")
                .field("channel_id", channel_id)
                .field("catalogued", catalogued)
                .finish(),
            Self::LeaveChannel {
                channel_id,
                named,
                threads,
                receipts,
                erase,
            } => f
                .debug_struct("LeaveChannel")
                .field("channel_id", channel_id)
                .field("named", named)
                .field("threads", threads)
                .field("receipts", receipts)
                .field("erase", erase)
                .finish(),
            Self::RevokeFromChannel {
                id,
                document_id,
                user_id,
                named,
                threads,
                receipts,
                erase,
            } => f
                .debug_struct("RevokeFromChannel")
                .field("id", id)
                .field("document_id", document_id)
                .field("user_id", user_id)
                .field("named", named)
                .field("threads", threads)
                .field("receipts", receipts)
                .field("erase", erase)
                .finish(),
            Self::CreateDirectMessage {
                channel_id,
                meta,
                segment,
                members,
            } => f
                .debug_struct("CreateDirectMessage")
                .field("channel_id", channel_id)
                .field("meta", meta)
                .field("segment", segment)
                .field("members", members)
                .finish(),
            Self::ListSpaceChannels { space_id } => f
                .debug_struct("ListSpaceChannels")
                .field("space_id", space_id)
                .finish(),
            Self::ListMemberChannels => f.write_str("ListMemberChannels"),
            Self::CreateSpace { space_id } => f
                .debug_struct("CreateSpace")
                .field("space_id", space_id)
                .finish(),
            Self::HoldInbound => f.write_str("HoldInbound"),
            Self::ReleaseInbound => f.write_str("ReleaseInbound"),
            Self::JoinCall { call, channel } => f
                .debug_struct("JoinCall")
                .field("call", call)
                .field("channel", channel)
                .finish(),
            Self::StartCall { call, channel } => f
                .debug_struct("StartCall")
                .field("call", call)
                .field("channel", channel)
                .finish(),
            Self::LeaveCall => f.write_str("LeaveCall"),
            Self::AskCallRoster {
                call,
                channel,
                meta,
            } => f
                .debug_struct("AskCallRoster")
                .field("call", call)
                .field("channel", channel)
                .field("meta", meta)
                .finish(),
            Self::CallMeta { call, meta } => f
                .debug_struct("CallMeta")
                .field("call", call)
                .field("meta", meta)
                .finish(),
            Self::CallDescription(field) => f.debug_tuple("CallDescription").field(field).finish(),
            Self::ShareStarted => f.write_str("ShareStarted"),
            Self::ShareStopped => f.write_str("ShareStopped"),
            Self::ChooseVideos(field) => f.debug_tuple("ChooseVideos").field(field).finish(),
            Self::MarkRead { live, finals } => f
                .debug_struct("MarkRead")
                .field("live", live)
                .field("finals", finals)
                .finish(),
            Self::MoveReadCursors { cursors } => f
                .debug_struct("MoveReadCursors")
                .field("cursors", cursors)
                .finish(),
            Self::MarkThreadRead { thread } => f
                .debug_struct("MarkThreadRead")
                .field("thread", thread)
                .finish(),
            Self::MarkAllRead => f.write_str("MarkAllRead"),
            Self::FetchActivity => f.write_str("FetchActivity"),
            Self::FetchConverter { family } => f
                .debug_struct("FetchConverter")
                .field("family", family)
                .finish(),
            Self::Shutdown => f.write_str("Shutdown"),
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "command_debug_tests.rs"]
mod tests;
