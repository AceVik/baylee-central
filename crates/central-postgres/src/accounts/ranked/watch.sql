-- The same credentials as credentials::authorize, read with the decision.
-- Only a caller without ranked authority gets no row.
WITH host AS (
    SELECT g.id, g.origin, a.ranked_epoch
    FROM central_identity.gateways g
    JOIN central_identity.gateway_approvals a ON a.gateway_id = g.id
    WHERE a.enabled AND a.ranked_verified AND g.deleted_at IS NULL
      AND ((g.official AND g.origin = $1)
        OR (NOT g.official AND (g.credential_digest = $2 OR g.id = (
            SELECT t.gateway_id FROM central_identity.gateway_tokens t
            WHERE t.digest = $2 AND t.ranked AND {live_token}
        ))))
), presented AS (
    SELECT k.sid, s.account_id, s.credential_revision
    FROM central_identity.gateway_sids k
    JOIN host ON host.origin = k.stream
    JOIN central_identity.sessions s ON s.digest = k.session_digest
    WHERE k.sid IN ($5, $6) AND k.purpose = 'admit' AND {plays}
      AND s.expires_at > statement_timestamp() AND {play_end} > statement_timestamp()
    UNION ALL
    SELECT p.sid, p.account_id, p.credential_revision
    FROM central_identity.play_sessions p
    JOIN host ON host.id = p.gateway_id AND host.origin = p.stream
    WHERE p.sid IN ($5, $6) AND p.expires_at > statement_timestamp()
), home AS (
    -- A proof must identify exactly one live session across both kinds.
    SELECT p.sid, a.id, count(*) OVER (PARTITION BY p.sid) AS copies
    FROM presented p JOIN central_identity.accounts a ON a.id = p.account_id
    WHERE a.credential_revision = p.credential_revision AND a.restored
      AND a.credential IS NOT NULL AND (a.legacy_id IS NULL OR a.legacy_closed)
)
SELECT EXISTS (
    SELECT FROM central_identity.ranked_matches m
    JOIN central_identity.ranked_hosts h ON h.host_id = m.host_id AND h.ranked_epoch = m.ranked_epoch
    JOIN home player ON player.sid = $5 AND player.copies = 1
    LEFT JOIN home viewer ON viewer.sid = $6 AND viewer.copies = 1
    WHERE m.id = $3 AND m.game_id = $4 AND m.state = 'playing'
      AND m.host_id = host.id AND m.ranked_epoch = host.ranked_epoch AND m.origin = host.origin
      AND m.lease_until > statement_timestamp() AND m.created_at >= h.continuity_since
      AND h.seen_at > statement_timestamp() - interval '5 minutes'
      AND NOT EXISTS (SELECT FROM central_identity.ranked_replicas r WHERE r.match_id = m.id)
      AND player.id IN (m.account_a, m.account_b)
      AND NOT EXISTS (
          SELECT FROM central_identity.suspensions s
          WHERE s.account_id IN (m.account_a, m.account_b, viewer.id)
            AND (s.until_day IS NULL OR s.until_day > (statement_timestamp() AT TIME ZONE 'UTC')::date)
      )
      AND ($6::bytea IS NULL OR (
          viewer.id NOT IN (m.account_a, m.account_b)
          AND EXISTS (
              SELECT FROM central_identity.social_contacts c
              WHERE c.low = least(player.id, viewer.id) AND c.high = greatest(player.id, viewer.id)
                AND c.accepted
          )
          AND NOT EXISTS (
              SELECT FROM central_identity.social_blocks b
              WHERE (b.owner = viewer.id AND b.blocked IN (m.account_a, m.account_b))
                 OR (b.blocked = viewer.id AND b.owner IN (m.account_a, m.account_b))
          )
      ))
) AS allowed
FROM host
