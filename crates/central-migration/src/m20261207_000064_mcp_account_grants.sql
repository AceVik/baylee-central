-- Three bounded slots per authenticated browser session. Normal browser cookie
-- rotation carries them forward. Replacing or deleting the session removes all.
CREATE TABLE central_identity.mcp_account_grants (
    session_digest bytea NOT NULL REFERENCES central_identity.sessions(digest)
        ON UPDATE CASCADE ON DELETE CASCADE,
    phase text NOT NULL CHECK (phase IN ('pending','code','access')),
    digest bytea NOT NULL UNIQUE CHECK (octet_length(digest)=32),
    resource text NOT NULL CHECK (octet_length(resource) BETWEEN 1 AND 2048),
    client_id text NOT NULL CHECK (octet_length(client_id) BETWEEN 1 AND 128),
    redirect_uri text NOT NULL CHECK (octet_length(redirect_uri) BETWEEN 1 AND 2048),
    challenge bytea CHECK (octet_length(challenge)=32),
    client_state text CHECK (octet_length(client_state) BETWEEN 1 AND 256),
    created_at timestamptz NOT NULL,
    expires_at timestamptz NOT NULL,
    PRIMARY KEY (session_digest,phase),
    CHECK ((phase='access') = (challenge IS NULL)),
    CHECK (phase='pending' OR client_state IS NULL),
    CHECK (expires_at > created_at AND expires_at <= created_at + interval '10 minutes')
);
REVOKE ALL ON central_identity.mcp_account_grants FROM PUBLIC;
