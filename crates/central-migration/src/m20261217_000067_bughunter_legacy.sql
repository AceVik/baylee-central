-- One reviewed 2026 baseline per migrated human account. The importer
-- can neither choose the release time nor read or edit the ledger.
CREATE TABLE central_identity.bughunter_legacy (
    account_id uuid PRIMARY KEY REFERENCES central_identity.accounts(id) ON DELETE CASCADE,
    submissions bigint NOT NULL CHECK (submissions BETWEEN 1 AND 4294967295),
    available_at timestamptz NOT NULL DEFAULT
        greatest(transaction_timestamp(), TIMESTAMPTZ '2026-12-31 23:00:00+00')
);

-- True for new, false for a verified replay, NULL for any invalid entry.
CREATE FUNCTION central_identity.stage_bughunter_legacy(p_account uuid, p_count bigint)
RETURNS boolean LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog AS $$
BEGIN
    IF p_count IS NULL OR p_count NOT BETWEEN 1 AND 4294967295 OR NOT EXISTS (
        SELECT 1 FROM central_identity.accounts a
        WHERE a.id=p_account AND uuid_extract_version(a.id)=7
          AND a.credential IS NOT NULL AND a.restored
          AND (a.legacy_id IS NULL OR a.legacy_closed)
          AND NOT EXISTS (SELECT 1 FROM central_identity.ai_players p WHERE p.account_id=a.id)
    ) THEN
        RETURN NULL;
    END IF;
    INSERT INTO central_identity.bughunter_legacy(account_id,submissions)
    VALUES(p_account,p_count) ON CONFLICT DO NOTHING;
    IF FOUND THEN
        RETURN true;
    END IF;
    RETURN (SELECT false FROM central_identity.bughunter_legacy
            WHERE account_id=p_account AND submissions=p_count);
END
$$;
REVOKE ALL ON FUNCTION central_identity.stage_bughunter_legacy(uuid,bigint) FROM PUBLIC;

CREATE OR REPLACE VIEW central_identity.bughunter_totals WITH (security_barrier=true) AS
    SELECT account_id,sum(n)::bigint AS confirmed FROM (
        SELECT account_id,count(*) AS n FROM central_identity.bughunter_receipts GROUP BY account_id
        UNION ALL
        SELECT account_id,submissions FROM central_identity.bughunter_legacy
        WHERE available_at<=statement_timestamp()
    ) totals GROUP BY account_id;

ALTER TABLE central_identity.advent_art DROP CONSTRAINT advent_art_source_check,
    ADD CONSTRAINT advent_art_source_check CHECK(source IN ('advent','ranked','bughunter'));
CREATE TABLE central_identity.bughunter_catalog (
    kind text PRIMARY KEY CHECK(kind IN ('sleeve','playmat')),
    art_id uuid NOT NULL UNIQUE,
    source text GENERATED ALWAYS AS ('bughunter'::text) STORED,
    FOREIGN KEY(art_id,kind) REFERENCES central_identity.advent_art(id,kind),
    FOREIGN KEY(art_id,source) REFERENCES central_identity.advent_art(id,source)
);

-- Only 2026 submissions qualify. Late enrollment and late artwork resolve
-- on the next authorized collection read, with no background jobs or copies.
CREATE VIEW central_identity.bughunter_available WITH (security_barrier=true) AS
    SELECT l.account_id,c.art_id,l.available_at AS earned_at
    FROM central_identity.bughunter_legacy l CROSS JOIN central_identity.bughunter_catalog c
    WHERE l.available_at<=statement_timestamp()
      AND l.submissions >= CASE c.kind WHEN 'sleeve' THEN 1 ELSE 10 END;
REVOKE ALL ON central_identity.bughunter_legacy, central_identity.bughunter_catalog,
    central_identity.bughunter_available FROM PUBLIC;

CREATE OR REPLACE VIEW central_identity.cosmetic_collection WITH (security_invoker=true) AS
    SELECT account_id,art_id,earned_at,year,door,NULL::smallint AS league,NULL::smallint AS division
    FROM central_identity.advent_entitlements
    UNION ALL
    SELECT u.account_id,c.art_id,u.earned_at,NULL::smallint,NULL::smallint,u.league,u.division
    FROM central_identity.ranked_cosmetic_unlocks u
    JOIN central_identity.ranked_cosmetic_catalog c USING(league,division)
    UNION ALL
    SELECT account_id,art_id,earned_at,NULL::smallint,NULL::smallint,NULL::smallint,NULL::smallint
    FROM central_identity.bughunter_available;

-- Keep the existing composite table-look FKs. A third, exclusive proof
-- path requires both the owner's baseline and a released matching item.
ALTER TABLE central_identity.cosmetic_equip_rights
    DROP CONSTRAINT cosmetic_equip_rights_check,
    ADD COLUMN bughunter_id uuid REFERENCES central_identity.bughunter_catalog(art_id) ON DELETE CASCADE,
    ADD COLUMN bughunter_owner uuid GENERATED ALWAYS AS
        (CASE WHEN bughunter_id IS NOT NULL THEN account_id END) STORED
        REFERENCES central_identity.bughunter_legacy(account_id) ON DELETE CASCADE,
    ADD CHECK((bughunter_id IS NOT NULL AND bughunter_id=art_id AND advent_id IS NULL
               AND league IS NULL AND division IS NULL)
           OR (bughunter_id IS NULL AND advent_id IS NOT NULL AND advent_id=art_id
               AND league IS NULL AND division IS NULL)
           OR (bughunter_id IS NULL AND advent_id IS NULL AND league IS NOT NULL AND division IS NOT NULL));

CREATE FUNCTION central_identity.check_bughunter_equip() RETURNS trigger
LANGUAGE plpgsql SET search_path=pg_catalog AS $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM central_identity.bughunter_available
                   WHERE account_id=NEW.account_id AND art_id=NEW.art_id) THEN
        RAISE EXCEPTION 'ineligible cosmetic' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END
$$;
REVOKE ALL ON FUNCTION central_identity.check_bughunter_equip() FROM PUBLIC;
CREATE TRIGGER check_bughunter_equip BEFORE INSERT OR UPDATE ON central_identity.cosmetic_equip_rights
FOR EACH ROW WHEN (NEW.bughunter_id IS NOT NULL) EXECUTE FUNCTION central_identity.check_bughunter_equip();
