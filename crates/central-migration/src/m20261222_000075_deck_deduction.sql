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
