-- The storage cap counts the bytes each account owns: the snapshots, the
-- deltas and the media of every document it owns (`SRV-383`).
--
-- A media row holds its size already. A snapshot and a delta take a size of
-- their own here, so the count is one sum and never a walk of the bucket.
-- The relay learns no new fact: it stores each blob and knows its length
-- (`ZK-061`). An inline delta takes the length of its frame. A delta in an
-- object, written before this change, counts zero until a compaction trims
-- it; so does a snapshot recorded while no cap was set.
ALTER TABLE snapshots ADD COLUMN size_bytes BIGINT NOT NULL DEFAULT 0;
ALTER TABLE updates ADD COLUMN size_bytes BIGINT NOT NULL DEFAULT 0;
UPDATE updates SET size_bytes = octet_length(wire) WHERE wire IS NOT NULL;

-- The count reads the documents of one owner.
CREATE INDEX documents_by_owner ON documents (owner_id);
