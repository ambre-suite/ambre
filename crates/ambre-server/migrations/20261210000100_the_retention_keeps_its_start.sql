-- How long the instance keeps a document, and when it took that value
-- (`SRV-388`). One row at most: a start that sets a retention writes it, and
-- a start with none clears it. A changed value moves `set_at`, and no
-- document expires before the warning window has passed since then, so a
-- retention set or shortened on a running instance never deletes at once.
CREATE TABLE instance_retention (
    singleton      BOOLEAN NOT NULL DEFAULT true,
    retention_secs BIGINT NOT NULL,
    set_at         BIGINT NOT NULL,
    CONSTRAINT instance_retention_pkey PRIMARY KEY (singleton),
    CONSTRAINT instance_retention_one_row CHECK (singleton)
);

-- The pass reads the oldest Prose, Trame and Toile documents first.
CREATE INDEX documents_expiring ON documents (created_at)
    WHERE doc_type IN ('prose', 'trame', 'toile');
