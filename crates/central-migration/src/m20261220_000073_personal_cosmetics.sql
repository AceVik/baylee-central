-- One owner per private still. No new privileges for the runtime or campaign
-- importers. Deletion retires both the art and any materialized table rights.
ALTER TABLE central_identity.advent_art
    DROP CONSTRAINT advent_art_source_check,
    ADD COLUMN personal_owner uuid REFERENCES central_identity.accounts(id) ON DELETE CASCADE,
    ADD COLUMN granted_at timestamptz,
    ADD UNIQUE(personal_owner,id),
    ADD CONSTRAINT advent_art_source_check CHECK (
        (source IN ('advent','ranked','bughunter') AND personal_owner IS NULL AND granted_at IS NULL)
        OR (source='personal' AND personal_owner IS NOT NULL AND granted_at IS NOT NULL
            AND kind IN ('sleeve','playmat') AND tier='standard' AND hevc_content IS NULL)
    );

CREATE OR REPLACE VIEW central_identity.cosmetic_collection WITH (security_invoker=true) AS
    SELECT account_id,art_id,earned_at,year,door,NULL::smallint AS league,NULL::smallint AS division
    FROM central_identity.advent_entitlements
    UNION ALL
    SELECT u.account_id,c.art_id,u.earned_at,NULL::smallint,NULL::smallint,u.league,u.division
    FROM central_identity.ranked_cosmetic_unlocks u
    JOIN central_identity.ranked_cosmetic_catalog c USING(league,division)
    UNION ALL
    SELECT account_id,art_id,earned_at,NULL::smallint,NULL::smallint,NULL::smallint,NULL::smallint
    FROM central_identity.bughunter_available
    UNION ALL
    SELECT personal_owner,id,granted_at,NULL::smallint,NULL::smallint,NULL::smallint,NULL::smallint
    FROM central_identity.advent_art WHERE source='personal';

-- A row without another proof must match the personal owner's exact pair.
ALTER TABLE central_identity.cosmetic_equip_rights
    DROP CONSTRAINT cosmetic_equip_rights_check,
    ADD COLUMN personal_owner uuid GENERATED ALWAYS AS
        (CASE WHEN advent_id IS NULL AND bughunter_id IS NULL AND league IS NULL
              AND division IS NULL THEN account_id END) STORED,
    ADD FOREIGN KEY(personal_owner,art_id) REFERENCES central_identity.advent_art(personal_owner,id)
        ON DELETE CASCADE,
    ADD CHECK(personal_owner IS NOT NULL
           OR (bughunter_id IS NOT NULL AND bughunter_id=art_id AND advent_id IS NULL
               AND league IS NULL AND division IS NULL)
           OR (bughunter_id IS NULL AND advent_id IS NOT NULL AND advent_id=art_id
               AND league IS NULL AND division IS NULL)
           OR (bughunter_id IS NULL AND advent_id IS NULL AND league IS NOT NULL AND division IS NOT NULL));
