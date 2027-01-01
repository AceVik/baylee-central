CREATE TABLE central_identity.suspensions (
    account_id uuid PRIMARY KEY REFERENCES central_identity.accounts(id) ON DELETE CASCADE,
    reason text NOT NULL CHECK (length(reason) BETWEEN 1 AND 240 AND reason !~ '[[:cntrl:]]'),
    until_day date
);
CREATE TABLE central_identity.announcements (
    id uuid PRIMARY KEY DEFAULT pg_catalog.uuidv7(),
    begins_at timestamptz NOT NULL,
    ends_at timestamptz NOT NULL CHECK (ends_at > begins_at),
    languages text[] NOT NULL CHECK (cardinality(languages) BETWEEN 1 AND 11),
    important boolean NOT NULL,
    body text NOT NULL CHECK (length(body) BETWEEN 1 AND 500 AND body !~ '[[:cntrl:]]')
);
CREATE TABLE central_identity.heartbeat_history (
    gateway_id uuid REFERENCES central_identity.gateways(id) ON DELETE CASCADE,
    seen_at timestamptz NOT NULL,
    version text NOT NULL,
    players integer,
    games integer,
    PRIMARY KEY (gateway_id, seen_at)
);
CREATE INDEX heartbeat_history_time ON central_identity.heartbeat_history(seen_at);
REVOKE ALL ON central_identity.suspensions, central_identity.announcements,
    central_identity.heartbeat_history FROM PUBLIC;

-- Both kinds of accepted heartbeat change last_seen. Failed updates leave no sample.
CREATE FUNCTION central_identity.remember_beat() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog AS $$
BEGIN
    IF NEW.last_seen IS NOT NULL AND NEW.last_seen IS DISTINCT FROM OLD.last_seen THEN
        INSERT INTO central_identity.heartbeat_history(gateway_id,seen_at,version,players,games)
        VALUES (NEW.id,NEW.last_seen,NEW.version,NEW.activity_players,NEW.activity_games)
        ON CONFLICT DO NOTHING;
    END IF;
    RETURN NULL;
END $$;
REVOKE ALL ON FUNCTION central_identity.remember_beat() FROM PUBLIC;
CREATE TRIGGER gateway_history AFTER UPDATE OF last_seen ON central_identity.gateways
    FOR EACH ROW EXECUTE FUNCTION central_identity.remember_beat();

-- An enrolled account's erasure takes the matching legacy row as well.
-- No caller supplies a legacy identifier to this trigger.
CREATE FUNCTION central_identity.erase_enrolled_legacy() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog AS $$
BEGIN
    DELETE FROM central_legacy.accounts WHERE legacy_id=OLD.legacy_id AND username_key=OLD.username_key;
    RETURN NULL;
END $$;
REVOKE ALL ON FUNCTION central_identity.erase_enrolled_legacy() FROM PUBLIC;
CREATE TRIGGER erase_enrolled_legacy AFTER DELETE ON central_identity.accounts
    FOR EACH ROW WHEN (OLD.legacy_id IS NOT NULL AND OLD.credential IS NOT NULL)
    EXECUTE FUNCTION central_identity.erase_enrolled_legacy();

CREATE TABLE central_identity.sweep_status (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    completed_at timestamptz NOT NULL
);
REVOKE ALL ON central_identity.sweep_status FROM PUBLIC;

-- Keep direct access to seasons read-only. Only a present administrator can
-- open a season now or close a currently running one. No backdating.
CREATE FUNCTION central_identity.change_season(actor uuid, season uuid, title text)
RETURNS SETOF uuid LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog AS $$
DECLARE
    instant timestamptz;
BEGIN
    IF NOT EXISTS (SELECT 1 FROM central_identity.account_roles
                   WHERE account_id=actor AND role='admin' FOR SHARE) THEN
        RETURN;
    END IF;
    instant := clock_timestamp();
    IF season IS NULL AND title IS NOT NULL AND btrim(title) <> '' AND title !~ '[[:cntrl:]]' THEN
        RETURN QUERY INSERT INTO central_identity.ranked_seasons(starts_at,name)
                     VALUES (instant,title) RETURNING id;
    ELSIF season IS NOT NULL AND title IS NULL THEN
        RETURN QUERY UPDATE central_identity.ranked_seasons SET ends_at=instant
                     WHERE id=season AND starts_at<instant AND (ends_at IS NULL OR ends_at>instant)
                     RETURNING id;
    END IF;
END $$;
REVOKE ALL ON FUNCTION central_identity.change_season(uuid,uuid,text) FROM PUBLIC;
