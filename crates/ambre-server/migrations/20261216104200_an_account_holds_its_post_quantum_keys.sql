-- The two post-quantum public keys of an account (`SRV-406`): the X-Wing key
-- a document key is wrapped to, and the ML-DSA-65 key that verifies a trust
-- anchor. The first key store writes both with the classical pair. An account
-- set up before this migration holds none, so each column admits NULL; a
-- value of another width is refused here as it is at the route.
ALTER TABLE users
    ADD COLUMN xwing_pubkey BYTEA,
    ADD COLUMN mldsa_pubkey BYTEA,
    ADD CONSTRAINT users_xwing_pubkey_width CHECK (octet_length(xwing_pubkey) = 1216),
    ADD CONSTRAINT users_mldsa_pubkey_width CHECK (octet_length(mldsa_pubkey) = 1952);
