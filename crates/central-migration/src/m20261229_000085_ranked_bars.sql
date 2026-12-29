-- An account an administrator keeps out of ranked play until a day, with the
-- reason they typed, which that player is shown (docs/administration.md
-- §"From the game client (25 December 2026)"). At most one an account: the latest
-- stands. It goes when it is lifted, with the account, and by the operator's sweep
-- once it is over.
CREATE TABLE central_identity.ranked_bars (
    account_id uuid PRIMARY KEY REFERENCES central_identity.accounts(id) ON DELETE CASCADE,
    set_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp(),
    until timestamptz NOT NULL,
    reason text NOT NULL CHECK (char_length(reason) BETWEEN 1 AND 200),
    CHECK (until > set_at AND until <= set_at + interval '367 days')
);
REVOKE ALL ON central_identity.ranked_bars FROM PUBLIC;
