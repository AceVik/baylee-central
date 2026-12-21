-- Historical receipts and actual match counters stay unchanged.
ALTER TABLE central_identity.ranked_deck_ratings
    ADD COLUMN placement_credit smallint NOT NULL DEFAULT 0
    CHECK (placement_credit BETWEEN 0 AND 10);

-- A new version may advance the placement of its starting pool without
-- becoming an Elo anchor or moving the 75 percent comparison point.
ALTER TABLE central_identity.ranked_deck_versions
    ADD COLUMN placement_root bytea,
    ADD FOREIGN KEY (account_id,format,placement_root)
        REFERENCES central_identity.ranked_deck_versions(account_id,format,version);
CREATE INDEX ranked_placement_family ON central_identity.ranked_deck_versions
    (account_id,format,placement_root);

CREATE OR REPLACE FUNCTION central_identity.ranked_earned_badge() RETURNS trigger
LANGUAGE plpgsql SECURITY INVOKER SET search_path = pg_catalog AS $$
DECLARE
    threshold integer := 10;
BEGIN
    IF TG_ARGV[0] = 'deck' THEN
        threshold := threshold - NEW.placement_credit;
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
