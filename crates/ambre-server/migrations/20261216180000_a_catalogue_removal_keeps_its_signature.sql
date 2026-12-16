-- An owner or an admin of a space signs the removal of a public channel from
-- its catalogue (`SRV-431`, audit W450).
--
-- A client once removed each catalogue entry the relay no longer listed, so
-- a relay that hid a channel made an admin sign its loss. The delete of a
-- public channel now carries a signature over the space and the channel, and
-- the relay keeps it after the channel is gone. Each client checks it before
-- it removes the entry. The relay learns the signer's key alone (`ZK-015`).
CREATE TABLE catalogue_removals (
    space_id      UUID NOT NULL,
    channel_id    UUID NOT NULL,
    signer_pubkey BYTEA NOT NULL,
    signature     BYTEA NOT NULL,
    CONSTRAINT catalogue_removals_pkey PRIMARY KEY (space_id, channel_id)
);
