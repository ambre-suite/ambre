-- When an owner put a document in the trash, or NULL for a live document
-- (`SRV-453`). The date is the whole state: the relay stores no name and no
-- identity of who deleted it (`ZK-071`). Every document of an existing relay
-- reads NULL, so it stays live. A nullable column with no default rewrites no
-- row, so the migration holds its lock for an instant.
ALTER TABLE documents ADD COLUMN trashed_at TIMESTAMPTZ;

-- The pass reads the documents that waited the longest first (`SRV-459`).
CREATE INDEX documents_trashed ON documents (trashed_at)
    WHERE trashed_at IS NOT NULL;
