-- When a client began to write a copy, or NULL once the copy is whole
-- (`SRV-462`). A document that still holds the date a day later was given up,
-- and the pass erases it. Every document of an existing relay reads NULL, so
-- it is no draft. A nullable column with no default rewrites no row.
ALTER TABLE documents ADD COLUMN draft_since TIMESTAMPTZ;

-- The pass reads the oldest drafts first (`SRV-463`).
CREATE INDEX documents_drafts ON documents (draft_since)
    WHERE draft_since IS NOT NULL;
