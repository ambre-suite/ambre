-- A member added to a direct message by someone who shares no space with
-- them is asked first (`SRV-435` to `SRV-444`, audit W641).
--
-- Their row waits as pending. The relay lists nothing of the channel to
-- them, sends them no share notice and serves them no key until they
-- accept. A decline deletes the row. The rows of everyone else read the
-- pending member as any other, so the log and a rotation stay whole.
ALTER TABLE document_members ADD COLUMN pending BOOLEAN NOT NULL DEFAULT false;

-- The caps count the rows of one account: its channels and its requests.
CREATE INDEX document_members_by_user ON document_members (user_id);
CREATE INDEX document_members_pending ON document_members (user_id) WHERE pending;

-- Each direct message an account created, kept a day, so the cap of a
-- rolling day holds after a delete of the channel.
CREATE TABLE direct_message_creations (
    user_id    UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT direct_message_creations_user_id_fkey FOREIGN KEY (user_id)
        REFERENCES users (id) ON DELETE CASCADE
);
CREATE INDEX direct_message_creations_by_user
    ON direct_message_creations (user_id, created_at);
