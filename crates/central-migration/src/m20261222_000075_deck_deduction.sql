-- The edit deduction a deck version has not won back yet; without a row it owes
-- nothing. Its opponent counts the version without it. A table of its own and
-- no new column on `ranked_deck_versions`: the startup check of the service
-- before this migration names every column that the runtime may update there, so
-- a right on a new one would keep that service, the deploy hook's way back, from
-- starting.
CREATE TABLE central_identity.ranked_deck_deductions (
    account_id uuid NOT NULL,
    format text NOT NULL,
    version bytea NOT NULL,
    owed integer NOT NULL CHECK (owed >= 0),
    PRIMARY KEY (account_id,format,version),
    FOREIGN KEY (account_id,format,version) REFERENCES central_identity.ranked_deck_versions
        (account_id,format,version) ON DELETE CASCADE
);
REVOKE ALL ON central_identity.ranked_deck_deductions FROM PUBLIC;

-- What a deck was before the one-time lift of the decks that began at 150
-- (`central-service --lift-decks-stdin`), and what the lift made of it, so
-- that it can be taken back. Only the operator's login writes it; the service
-- reads it for the owner's data export.
CREATE TABLE central_identity.ranked_deck_lifts (
    account_id uuid NOT NULL,
    format text NOT NULL,
    version bytea NOT NULL,
    elo_before integer NOT NULL CHECK (elo_before >= 150),
    elo_after integer NOT NULL CHECK (elo_after > elo_before),
    owed_before integer NOT NULL CHECK (owed_before >= 0),
    owed_after integer NOT NULL CHECK (owed_after >= 0),
    anchor_before integer CHECK (anchor_before >= 150),
    anchor_after integer CHECK (anchor_after >= 150),
    -- Once every rating is held: a list played later has a later first game.
    lifted_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (account_id,format,version),
    FOREIGN KEY (account_id,format,version) REFERENCES central_identity.ranked_deck_versions
        (account_id,format,version) ON DELETE CASCADE
);
REVOKE ALL ON central_identity.ranked_deck_lifts FROM PUBLIC;
