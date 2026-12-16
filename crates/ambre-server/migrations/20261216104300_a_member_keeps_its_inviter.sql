-- The member who invited each row, which no rotation rewrites (`SRV-411`,
-- audit `W616`). `invited_by` names the wrapper of the current copy, so a
-- rotation moves it to the rotator; a reclaim of an address then told the
-- rotator, or nobody, in place of the member who invited the account. A
-- row inserted without the column takes its wrapper, the inviter at the
-- time of the insert. A re-invite writes both.
ALTER TABLE document_members ADD COLUMN admitted_by UUID;
ALTER TABLE document_members ADD CONSTRAINT document_members_admitted_by_fkey
    FOREIGN KEY (admitted_by) REFERENCES users (id);
UPDATE document_members SET admitted_by = invited_by;

CREATE FUNCTION document_members_admitted_by() RETURNS trigger AS $$
BEGIN
    NEW.admitted_by := COALESCE(NEW.admitted_by, NEW.invited_by);
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER document_members_admitted_by
    BEFORE INSERT ON document_members
    FOR EACH ROW EXECUTE FUNCTION document_members_admitted_by();
