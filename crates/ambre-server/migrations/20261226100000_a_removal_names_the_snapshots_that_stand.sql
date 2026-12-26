-- A removal names the snapshots of the member it ends that stand
-- (`SRV-490`). The client that signs it checks a signature over the digest of
-- each one, so the relay keeps both.
--
-- The digest is the one a confirmation already carries (`AUTHOR-031`), of a
-- blob the relay stores. The relay learns nothing new. The author's own
-- confirmation signs the digest too, and an open still trusts no snapshot
-- whole on it (`AUTHOR-030`).
--
-- A row confirmed before this migration has no digest, so no removal names it.
ALTER TABLE snapshots
    ADD COLUMN confirm_blob BYTEA,
    ADD COLUMN author_blob BYTEA,
    ADD COLUMN author_signature BYTEA,
    ADD CONSTRAINT snapshots_confirm_blob_check
        CHECK (confirm_blob IS NULL OR confirm_signature IS NOT NULL),
    ADD CONSTRAINT snapshots_author_signature_check
        CHECK ((author_blob IS NULL) = (author_signature IS NULL));
