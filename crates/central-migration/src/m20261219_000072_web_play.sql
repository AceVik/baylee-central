-- A browser's sign-in at a gateway (docs/accounts/pairing.md, "Signing in at a
-- gateway from the browser"; Baylee baylee:docs/proposals/browser-sign-in.md). The
-- website gives the gateway's page a code, the gateway redeems it under its own
-- credential, and what it gets is a play session: a `sid` at that one gateway,
-- for which Central holds and hands out no bearer.
--
-- Two new tables, and triggers that end what stands in them. No existing
-- table, column or right changes, so the previous release starts and serves
-- over this schema; the triggers run as their owner, so that release ends play
-- sessions too without any right on tables it does not know.

-- One code: 60 seconds, deleted by the first redeem that names it. Only its
-- digest is kept. It goes with the website session that approved it.
CREATE TABLE central_identity.play_codes (
    digest bytea PRIMARY KEY CHECK (octet_length(digest) = 32),
    account_id uuid NOT NULL REFERENCES central_identity.accounts(id) ON DELETE CASCADE,
    session_digest bytea NOT NULL REFERENCES central_identity.sessions(digest)
        ON UPDATE CASCADE ON DELETE CASCADE,
    credential_revision bigint NOT NULL CHECK (credential_revision > 0),
    gateway_id uuid NOT NULL REFERENCES central_identity.gateways(id) ON DELETE CASCADE,
    -- The origin the page was asked for: the token's `aud`. The official
    -- gateway answers for more than one.
    audience text NOT NULL CHECK (octet_length(audience) BETWEEN 1 AND 256),
    challenge bytea NOT NULL CHECK (octet_length(challenge) = 32),
    -- The password proof the play session's 12 hours count from.
    proven_at timestamptz NOT NULL,
    created_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp(),
    expires_at timestamptz NOT NULL,
    CONSTRAINT play_code_lifetime
        CHECK (expires_at > created_at AND expires_at <= created_at + interval '60 seconds'),
    CONSTRAINT play_code_proof CHECK (proven_at <= created_at)
);
CREATE INDEX play_codes_account ON central_identity.play_codes(account_id);
CREATE INDEX play_codes_session ON central_identity.play_codes(session_digest);
CREATE INDEX play_codes_gateway ON central_identity.play_codes(gateway_id);
CREATE INDEX play_codes_expiry ON central_identity.play_codes(expires_at);

-- One play session: an account at one gateway, at most one each. `sid` is what
-- the gateway's tokens name; `id` is what the account page names.
CREATE TABLE central_identity.play_sessions (
    sid bytea PRIMARY KEY CHECK (octet_length(sid) = 16),
    id uuid NOT NULL UNIQUE DEFAULT pg_catalog.uuidv7()
        CHECK (pg_catalog.uuid_extract_version(id) IS NOT DISTINCT FROM 7),
    account_id uuid NOT NULL REFERENCES central_identity.accounts(id) ON DELETE CASCADE,
    credential_revision bigint NOT NULL CHECK (credential_revision > 0),
    gateway_id uuid NOT NULL REFERENCES central_identity.gateways(id) ON DELETE CASCADE,
    stream text NOT NULL REFERENCES central_identity.gateway_streams(origin),
    audience text NOT NULL CHECK (octet_length(audience) BETWEEN 1 AND 256),
    -- The website session it was started from, whose sign-out ends it. A
    -- website session that merely ran out, or was replaced, leaves it.
    website_session bytea REFERENCES central_identity.sessions(digest)
        ON UPDATE CASCADE ON DELETE SET NULL,
    proven_at timestamptz NOT NULL,
    created_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp(),
    expires_at timestamptz NOT NULL,
    CONSTRAINT play_session_one_each UNIQUE (account_id, gateway_id),
    CONSTRAINT play_session_lifetime
        CHECK (expires_at > created_at AND expires_at <= proven_at + interval '12 hours'),
    CONSTRAINT play_session_proof CHECK (proven_at <= created_at)
);
CREATE INDEX play_sessions_gateway ON central_identity.play_sessions(gateway_id);
CREATE INDEX play_sessions_website ON central_identity.play_sessions(website_session);
CREATE INDEX play_sessions_expiry ON central_identity.play_sessions(expires_at);

REVOKE ALL ON central_identity.play_codes, central_identity.play_sessions FROM PUBLIC;

-- Every end of a play session is a revocation of its `sid`, whichever statement
-- ended it, numbered as every other one's (migration 000024).
CREATE TRIGGER play_session_revoked AFTER DELETE ON central_identity.play_sessions
    FOR EACH ROW EXECUTE FUNCTION central_identity.revoke_sid();

-- A new credential revision (password change, reset, an invalidated move) and a
-- deleted account end the account's play sessions, as they end its sessions. The
-- locks come in the order every other path takes them: the account (held), its
-- sessions, the streams by origin, then the rows; so two of them wait on each
-- other and never in a circle. A deleted account takes the gateways it owns with
-- it, and what others play there: in the same order, not by the cascade, which
-- would come to those streams last. An account without any pays three lookups.
CREATE FUNCTION central_identity.end_account_play() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog AS $$
BEGIN
    IF EXISTS (SELECT 1 FROM central_identity.play_sessions p WHERE p.account_id = OLD.id)
        OR EXISTS (SELECT 1 FROM central_identity.play_codes c WHERE c.account_id = OLD.id)
        OR (TG_OP = 'DELETE' AND EXISTS (SELECT 1 FROM central_identity.play_sessions p
            JOIN central_identity.gateways g ON g.id = p.gateway_id WHERE g.owner_id = OLD.id))
    THEN
        PERFORM 1 FROM central_identity.sessions s
        WHERE s.account_id = OLD.id ORDER BY s.digest FOR UPDATE;
        PERFORM 1 FROM central_identity.gateway_streams t
        WHERE t.origin IN (
            SELECT p.stream FROM central_identity.play_sessions p WHERE p.account_id = OLD.id
            UNION ALL
            SELECT p.stream FROM central_identity.play_sessions p
            JOIN central_identity.gateways g ON g.id = p.gateway_id
            WHERE TG_OP = 'DELETE' AND g.owner_id = OLD.id
            UNION ALL
            SELECT i.stream FROM central_identity.gateway_sids i
            JOIN central_identity.sessions s ON s.digest = i.session_digest
            WHERE s.account_id = OLD.id)
        ORDER BY t.origin FOR NO KEY UPDATE;
        DELETE FROM central_identity.play_codes c WHERE c.account_id = OLD.id;
        DELETE FROM central_identity.play_sessions p WHERE p.account_id = OLD.id
            OR (TG_OP = 'DELETE' AND p.gateway_id IN (
                SELECT g.id FROM central_identity.gateways g WHERE g.owner_id = OLD.id));
    END IF;
    IF TG_OP = 'DELETE' THEN
        RETURN OLD;
    END IF;
    RETURN NULL;
END;
$$;
REVOKE ALL ON FUNCTION central_identity.end_account_play() FROM PUBLIC;
CREATE TRIGGER account_credential_ends_play
    AFTER UPDATE OF credential, credential_revision ON central_identity.accounts
    FOR EACH ROW WHEN (OLD.credential_revision IS DISTINCT FROM NEW.credential_revision
        OR NEW.credential IS NULL)
    EXECUTE FUNCTION central_identity.end_account_play();
CREATE TRIGGER account_deletion_ends_play BEFORE DELETE ON central_identity.accounts
    FOR EACH ROW EXECUTE FUNCTION central_identity.end_account_play();

-- A disabled gateway (an administrator's decision, or its owner deleting it) ends
-- every play session at it and every code for it.
CREATE FUNCTION central_identity.end_gateway_play() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog AS $$
BEGIN
    PERFORM 1 FROM central_identity.gateway_streams t
    WHERE t.origin IN (SELECT p.stream FROM central_identity.play_sessions p
                       WHERE p.gateway_id = OLD.gateway_id)
    ORDER BY t.origin FOR NO KEY UPDATE;
    DELETE FROM central_identity.play_codes c WHERE c.gateway_id = OLD.gateway_id;
    DELETE FROM central_identity.play_sessions p WHERE p.gateway_id = OLD.gateway_id;
    RETURN NULL;
END;
$$;
REVOKE ALL ON FUNCTION central_identity.end_gateway_play() FROM PUBLIC;
CREATE TRIGGER disabled_gateway_ends_play
    AFTER UPDATE OF enabled ON central_identity.gateway_approvals
    FOR EACH ROW WHEN (OLD.enabled AND NOT NEW.enabled)
    EXECUTE FUNCTION central_identity.end_gateway_play();
