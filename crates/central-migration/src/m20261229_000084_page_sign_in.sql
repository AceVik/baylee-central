-- Signing in from Baylee's own page (docs/accounts/page-sign-in.md). A third kind of
-- session beside the installed client's and the website's, the codes the
-- website approves it with, one-use tickets for the sockets a page cannot
-- authenticate with a header, and which of an account's two clients has its
-- place in the ranked queue.
--
-- Three new tables. No right on an older table changes, so the previous
-- release's role check passes over this schema. It does not know the kind
-- `page`: before going back to it the page sessions are deleted
-- (docs/operations.md, "Baylee's own page").

-- 1. The kind. A page session has no refresh token, always a proof and always
--    an end no renewal moves. How long it may be idle and how long it lives in
--    all are the service's two named values (`central_api::page`); the table
--    holds them to a day.
DO $$
DECLARE
    found text[];
BEGIN
    SELECT array_agg(c.conname) INTO found
    FROM pg_catalog.pg_constraint c
    WHERE c.conrelid = 'central_identity.sessions'::regclass AND c.contype = 'c'
      AND c.conkey = ARRAY[(SELECT a.attnum FROM pg_catalog.pg_attribute a
          WHERE a.attrelid = c.conrelid AND a.attname = 'kind')]::smallint[];
    IF pg_catalog.array_length(found, 1) IS DISTINCT FROM 1 THEN
        RAISE EXCEPTION 'sessions: expected one check of the kind alone';
    END IF;
    EXECUTE pg_catalog.format('ALTER TABLE central_identity.sessions DROP CONSTRAINT %I', found[1]);
END
$$;
ALTER TABLE central_identity.sessions ADD CONSTRAINT sessions_kind_check
    CHECK (kind IN ('native', 'browser', 'page'));

ALTER TABLE central_identity.sessions DROP CONSTRAINT session_lifetime;
ALTER TABLE central_identity.sessions ADD CONSTRAINT session_lifetime CHECK (
    expires_at > created_at
    AND (proven_at IS NULL OR proven_at <= created_at)
    AND (
        (kind = 'native'
         AND refresh_digest IS NULL
         AND previous_refresh_digest IS NULL
         AND refresh_expires_at IS NULL
         AND absolute_expires_at IS NULL
         AND expires_at <= COALESCE(proven_at, created_at) + interval '12 hours')
        OR
        (kind = 'browser'
         AND expires_at <= created_at + interval '30 days'
         AND (refresh_expires_at IS NULL OR refresh_expires_at > created_at)
         AND (absolute_expires_at IS NULL OR (
             absolute_expires_at > created_at
             AND absolute_expires_at <= created_at + interval '30 days'
             AND expires_at <= absolute_expires_at
             AND (refresh_expires_at IS NULL OR refresh_expires_at <= absolute_expires_at)
         )))
        OR
        (kind = 'page'
         AND refresh_digest IS NULL
         AND previous_refresh_digest IS NULL
         AND refresh_expires_at IS NULL
         AND proven_at IS NOT NULL
         AND absolute_expires_at IS NOT NULL
         AND absolute_expires_at <= proven_at + interval '24 hours'
         AND expires_at <= absolute_expires_at)
    )
);

-- Central's half of what opens the master key the page keeps in the browser: 32
-- random bytes, sealed under a key of the service's (version, nonce, bytes,
-- tag). It is in the session's own row, so it ends with it whatever ends it,
-- and only a page session has one.
ALTER TABLE central_identity.sessions
    ADD COLUMN page_half bytea CHECK (octet_length(page_half) = 73);
ALTER TABLE central_identity.sessions ADD CONSTRAINT session_page_half
    CHECK ((kind = 'page') = (page_half IS NOT NULL));

-- 2. One code: 60 seconds, deleted by the first redeem that names it. Only its
--    digest is kept. It goes with the website session that approved it, unless
--    that session was there for the approval alone and ended with it.
CREATE TABLE central_identity.page_codes (
    digest bytea PRIMARY KEY CHECK (octet_length(digest) = 32),
    account_id uuid NOT NULL REFERENCES central_identity.accounts(id) ON DELETE CASCADE,
    -- NULL once the website session ended with its approval.
    session_digest bytea REFERENCES central_identity.sessions(digest)
        ON UPDATE CASCADE ON DELETE CASCADE,
    credential_revision bigint NOT NULL CHECK (credential_revision > 0),
    epoch bigint NOT NULL CHECK (epoch > 0),
    -- The page's origin when the code was made: a code for an origin that is
    -- no longer the configured one opens nothing.
    origin text NOT NULL CHECK (octet_length(origin) BETWEEN 1 AND 256),
    public_key bytea NOT NULL CHECK (octet_length(public_key) = 32),
    challenge bytea NOT NULL CHECK (octet_length(challenge) = 32),
    -- NULL until the website approved it.
    sealed bytea CHECK (octet_length(sealed) = 80),
    -- The password proof the page session's end counts from.
    proven_at timestamptz NOT NULL,
    created_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp(),
    expires_at timestamptz NOT NULL,
    CONSTRAINT page_code_lifetime
        CHECK (expires_at > created_at AND expires_at <= created_at + interval '60 seconds'),
    CONSTRAINT page_code_proof CHECK (proven_at <= created_at),
    CONSTRAINT page_code_session CHECK (session_digest IS NOT NULL OR sealed IS NOT NULL)
);
CREATE INDEX page_codes_account ON central_identity.page_codes(account_id);
CREATE INDEX page_codes_session ON central_identity.page_codes(session_digest);
CREATE INDEX page_codes_expiry ON central_identity.page_codes(expires_at);

-- 3. One ticket: 30 seconds, one use, one kind of socket at one origin. It goes
--    with the page session that asked for it.
CREATE TABLE central_identity.socket_tickets (
    digest bytea PRIMARY KEY CHECK (octet_length(digest) = 32),
    session_digest bytea NOT NULL REFERENCES central_identity.sessions(digest) ON DELETE CASCADE,
    socket text NOT NULL CHECK (socket IN ('push', 'tower')),
    origin text NOT NULL CHECK (octet_length(origin) BETWEEN 1 AND 2048),
    created_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp(),
    expires_at timestamptz NOT NULL,
    CONSTRAINT socket_ticket_lifetime
        CHECK (expires_at > created_at AND expires_at <= created_at + interval '30 seconds')
);
CREATE INDEX socket_tickets_session ON central_identity.socket_tickets(session_digest);
CREATE INDEX socket_tickets_expiry ON central_identity.socket_tickets(expires_at);

-- 4. The tickets in the ranked queue the page has. An account has one place,
--    and now two clients that may want it. No row is the installed client's,
--    as every ticket was before this migration.
CREATE TABLE central_identity.ranked_page_tickets (
    account_id uuid NOT NULL,
    request_id uuid NOT NULL,
    PRIMARY KEY (account_id, request_id),
    FOREIGN KEY (account_id, request_id)
        REFERENCES central_identity.ranked_tickets(account_id, request_id) ON DELETE CASCADE
);

REVOKE ALL ON central_identity.page_codes, central_identity.socket_tickets,
    central_identity.ranked_page_tickets FROM PUBLIC;

-- 5. A fault found while playing from the page counts like one found in the
--    installed client. The same function with both kinds; nothing else in it
--    changes, and its owner and rights stay.
CREATE OR REPLACE FUNCTION central_identity.record_bughunter(p_report uuid, p_sid bytea, p_request bytea)
RETURNS void LANGUAGE sql SECURITY DEFINER SET search_path=pg_catalog AS $$
    INSERT INTO central_identity.bughunter_receipts(receipt,account_id)
    SELECT sha256('bughunter-credit-v1'::bytea || uuid_send(a.id) || p_request), a.id
    FROM central_identity.reports r
    JOIN central_identity.gateways g ON g.id=r.gateway_id AND g.official AND g.deleted_at IS NULL
    JOIN central_identity.gateway_sids k ON k.stream=g.origin AND k.sid=p_sid
    JOIN central_identity.sessions s ON s.digest=k.session_digest AND s.kind IN ('native','page')
    JOIN central_identity.accounts a ON a.id=s.account_id AND a.credential_revision=s.credential_revision
    LEFT JOIN central_identity.ranked_replicas replica ON replica.match_id=k.ranked_match
    WHERE r.id=p_report AND r.created_at >= TIMESTAMPTZ '2026-12-31 23:00:00+00'
      AND r.bughunter_key=sha256('bughunter-submission-v1'::bytea || uuid_send(a.id) || p_request)
      AND octet_length(p_request)=16 AND a.credential IS NOT NULL AND a.restored
      AND s.expires_at > transaction_timestamp() AND NOT k.ai_seat
      AND (k.purpose='admit' OR (k.purpose='ranked'
          AND k.ranked_generation IS NOT DISTINCT FROM replica.generation
          AND k.ranked_proof_until > transaction_timestamp()))
      AND NOT EXISTS (SELECT 1 FROM central_identity.ai_players p WHERE p.account_id=a.id)
    ON CONFLICT DO NOTHING
$$;
