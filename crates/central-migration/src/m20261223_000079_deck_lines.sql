-- Which deck a list is a variant of, and what the variants of a deck have lost
-- and not won back: the next one starts lower by that. A list without a row is
-- nobody's variant and none of its own has lost anything, which holds for
-- every list first played before this migration. A table of its own for the
-- reason given in migration 000075.
CREATE TABLE central_identity.ranked_deck_lines (
    account_id uuid NOT NULL,
    format text NOT NULL,
    version bytea NOT NULL,
    -- The version the line began with; for that one the version itself.
    head bytea NOT NULL,
    -- Where a variant had started if none before it had lost.
    start integer CHECK (start >= 150),
    -- Kept with the line's first version.
    lost integer NOT NULL DEFAULT 0 CHECK (lost >= 0),
    PRIMARY KEY (account_id,format,version),
    FOREIGN KEY (account_id,format,version) REFERENCES central_identity.ranked_deck_versions
        (account_id,format,version) ON DELETE CASCADE,
    FOREIGN KEY (account_id,format,head) REFERENCES central_identity.ranked_deck_versions
        (account_id,format,version) ON DELETE CASCADE,
    CHECK ((start IS NULL) = (head = version)),
    CHECK (lost = 0 OR head = version)
);
REVOKE ALL ON central_identity.ranked_deck_lines FROM PUBLIC;
