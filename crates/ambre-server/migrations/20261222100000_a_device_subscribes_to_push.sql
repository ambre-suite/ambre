-- Web Push (`ambre-spec-murmure-notifications.md`, `ZK-016`).
--
-- The relay learns the push subscription of each device, and the copy of the
-- notification level a member set on a channel. Nothing else: a push carries
-- no payload, so the relay keeps no key of the subscription.

-- One row per browser of the user. The endpoint is the address the push
-- service hands the browser, unique across accounts: a browser that signs in
-- to another account moves its row there.
CREATE TABLE push_subscriptions (
    id         UUID NOT NULL,
    user_id    UUID NOT NULL,
    endpoint   TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT push_subscriptions_pkey PRIMARY KEY (id),
    CONSTRAINT push_subscriptions_endpoint_key UNIQUE (endpoint),
    CONSTRAINT push_subscriptions_user_id_fkey FOREIGN KEY (user_id)
        REFERENCES users (id) ON DELETE CASCADE
);
CREATE INDEX push_subscriptions_by_user ON push_subscriptions (user_id);

-- The level a member set on a channel. No row reads as the default, which
-- the member count of the channel decides (`MURMURE-267`).
CREATE TABLE push_levels (
    user_id    UUID NOT NULL,
    channel_id UUID NOT NULL,
    level      TEXT NOT NULL,
    CONSTRAINT push_levels_pkey PRIMARY KEY (user_id, channel_id),
    CONSTRAINT push_levels_user_id_fkey FOREIGN KEY (user_id)
        REFERENCES users (id) ON DELETE CASCADE,
    CONSTRAINT push_levels_channel_id_fkey FOREIGN KEY (channel_id)
        REFERENCES channels (id) ON DELETE CASCADE,
    CONSTRAINT push_levels_level_check CHECK (level IN ('all', 'mentions', 'none'))
);
