-- A user deletes their account (`ambre-spec-session.md` section 3). The row
-- stays, with its public keys alone: a member who stays checks past edits and
-- opens old key copies under them (`SRV-477`). Every other column of the
-- account is emptied. NULL for each account of an existing relay.
ALTER TABLE users ADD COLUMN deleted_at TIMESTAMPTZ;
ALTER TABLE users ADD CONSTRAINT users_deleted_holds_nothing CHECK (
    deleted_at IS NULL OR (
        master_key_enc IS NULL AND master_key_salt IS NULL
        AND oidc_provider IS NULL AND oidc_issuer IS NULL AND oidc_subject IS NULL
        AND NOT email_verified AND settings_document IS NULL AND avatar IS NULL
    )
);

-- The pictures of a deleted account, swept until no link to put one can still
-- write (`SRV-481`). `sweep_due` is in Unix seconds, as that of a document.
CREATE TABLE account_erasures (
    user_id   UUID NOT NULL,
    sweep_due BIGINT NOT NULL,
    CONSTRAINT account_erasures_pkey PRIMARY KEY (user_id),
    CONSTRAINT account_erasures_user_id_fkey FOREIGN KEY (user_id)
        REFERENCES users (id) ON DELETE CASCADE
);

-- No table gives a deleted account a new row (`SRV-480`). The read locks the
-- row of the account against the delete, as the foreign key does, so an insert
-- and a delete that race are ordered. The argument names the column that holds
-- the account.
CREATE FUNCTION refuse_deleted_account() RETURNS trigger AS $$
DECLARE
    deleted TIMESTAMPTZ;
BEGIN
    SELECT u.deleted_at INTO deleted FROM users u
        WHERE u.id = (to_jsonb(NEW) ->> TG_ARGV[0])::uuid FOR KEY SHARE;
    IF deleted IS NOT NULL THEN
        RAISE EXCEPTION 'the account is deleted'
            USING ERRCODE = 'foreign_key_violation', CONSTRAINT = 'account_is_deleted';
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER refuse_deleted_account BEFORE INSERT ON documents
    FOR EACH ROW EXECUTE FUNCTION refuse_deleted_account('owner_id');
CREATE TRIGGER refuse_deleted_account BEFORE INSERT ON document_members
    FOR EACH ROW EXECUTE FUNCTION refuse_deleted_account('user_id');
CREATE TRIGGER refuse_deleted_account BEFORE INSERT ON organization_members
    FOR EACH ROW EXECUTE FUNCTION refuse_deleted_account('user_id');
CREATE TRIGGER refuse_deleted_account BEFORE INSERT ON sessions
    FOR EACH ROW EXECUTE FUNCTION refuse_deleted_account('user_id');
CREATE TRIGGER refuse_deleted_account BEFORE INSERT ON push_subscriptions
    FOR EACH ROW EXECUTE FUNCTION refuse_deleted_account('user_id');
CREATE TRIGGER refuse_deleted_account BEFORE INSERT ON push_levels
    FOR EACH ROW EXECUTE FUNCTION refuse_deleted_account('user_id');
CREATE TRIGGER refuse_deleted_account BEFORE INSERT ON direct_message_creations
    FOR EACH ROW EXECUTE FUNCTION refuse_deleted_account('user_id');
