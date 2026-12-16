-- The one digest each snapshot identifier may be signed for (`SRV-414`, audit
-- `W608`). The first upload link of an identifier records the digest it
-- signs. A later link of the same identifier is signed for that digest
-- alone, so no second link puts other bytes over a confirmed snapshot within
-- the life of the first.
CREATE TABLE snapshot_upload_digests (
    document_id UUID NOT NULL,
    snapshot_id UUID NOT NULL,
    sha256      BYTEA NOT NULL,
    CONSTRAINT snapshot_upload_digests_pkey PRIMARY KEY (document_id, snapshot_id),
    CONSTRAINT snapshot_upload_digests_document_id_fkey FOREIGN KEY (document_id)
        REFERENCES documents (id) ON DELETE CASCADE,
    CONSTRAINT snapshot_upload_digests_sha256_width CHECK (octet_length(sha256) = 32)
);
