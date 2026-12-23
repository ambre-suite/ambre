-- The id of the picture a user set as their avatar, or NULL for the initials
-- (`ambre-spec-profile.md section 3`). The relay mints a fresh id with each
-- upload link, and the object lies under the branch of the account. The
-- picture is the one object the relay holds in the clear (`ZK-018`).
ALTER TABLE users ADD COLUMN avatar UUID;
