-- One row per sign-in of an account on one device (`ambre-spec-session.md`
-- section 3). The row outlives each renewal of the token pair, and its delete
-- is the end of the session (`SRV-466`).
--
-- `name_sealed` is the browser and the system, sealed by the device under a
-- key the account alone derives (`ZK-072`). The relay stores no address and no
-- user agent. Both times are cut to the hour. `signed_in_at` is NULL for a
-- session opened before this table: the relay never knew when.
CREATE TABLE sessions (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name_sealed BYTEA,
    signed_in_at TIMESTAMPTZ,
    last_used_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX sessions_of_user ON sessions (user_id, last_used_at DESC);
CREATE INDEX sessions_by_use ON sessions (last_used_at);

-- The subscription of a device goes with its session (`PUSH-029`). NULL for a
-- subscription stored before this column, until the device subscribes again.
ALTER TABLE push_subscriptions
    ADD COLUMN session_id UUID REFERENCES sessions(id) ON DELETE CASCADE;
CREATE INDEX push_subscriptions_of_session ON push_subscriptions (session_id);
