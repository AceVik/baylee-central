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

-- Games of a deck that counted nothing before it was placed: they are in its
-- rating's games, wins, losses and draws, but not in its placement progress.
-- A rating without a row has none.
CREATE TABLE central_identity.ranked_deck_uncounted (
    season_id uuid NOT NULL REFERENCES central_identity.ranked_seasons(id),
    format text NOT NULL,
    account_id uuid NOT NULL,
    version bytea NOT NULL,
    games integer NOT NULL CHECK (games > 0),
    PRIMARY KEY (season_id,format,account_id,version),
    FOREIGN KEY (account_id,format,version) REFERENCES central_identity.ranked_deck_versions
        (account_id,format,version) ON DELETE CASCADE
);
REVOKE ALL ON central_identity.ranked_deck_uncounted FROM PUBLIC;
-- The key does not serve the erasure of an account.
CREATE INDEX ranked_deck_uncounted_version ON central_identity.ranked_deck_uncounted
    (account_id,format,version);

CREATE OR REPLACE FUNCTION central_identity.ranked_earned_badge() RETURNS trigger
LANGUAGE plpgsql SECURITY INVOKER SET search_path = pg_catalog AS $$
DECLARE
    threshold integer := 10;
BEGIN
    IF TG_ARGV[0] = 'deck' THEN
        threshold := threshold - NEW.placement_credit;
        -- Until the grants are applied the service before this migration still
        -- settles. It has no right to this table, and all its games count.
        IF NEW.games >= threshold
            AND has_table_privilege('central_identity.ranked_deck_uncounted', 'SELECT') THEN
            threshold := threshold + COALESCE((SELECT u.games
                FROM central_identity.ranked_deck_uncounted u
                WHERE (u.season_id,u.format,u.account_id,u.version)
                    = (NEW.season_id,NEW.format,NEW.account_id,NEW.version)), 0);
        END IF;
    END IF;
    IF NEW.games < threshold THEN RETURN NULL; END IF;
    IF TG_OP = 'UPDATE' THEN
        IF OLD.games >= threshold AND (OLD.league,OLD.division) = (NEW.league,NEW.division) THEN
            RETURN NULL;
        END IF;
    END IF;
    INSERT INTO central_identity.ranked_badge_peaks(account_id,season_id,track,format,league,division)
        VALUES (NEW.account_id,NEW.season_id,TG_ARGV[0],NEW.format,NEW.league,NEW.division)
        ON CONFLICT DO NOTHING;
    RETURN NULL;
END;
$$;
REVOKE ALL ON FUNCTION central_identity.ranked_earned_badge() FROM PUBLIC;
