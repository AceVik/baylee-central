-- Signing in with a device's own key (docs/accounts/device-sign-in.md): the
-- devices an account's holder turned it on for, and which session one of them
-- made.
--
-- One new table and one new column. No right on an older table changes, so the
-- previous release's role check passes over this schema. That release reads a
-- device session as one whose password was proven long ago: it is no fresh
-- sign-in there either, and it ends within its thirty minutes, since that
-- release cannot renew it.

-- 1. The devices. The public half of a key the device keeps, and Central's half
--    of what opens the master key put away on the device: 32 random bytes, sealed
--    under a key of the service's (version, nonce, bytes, tag). Neither signs
--    anybody in, and neither says which finger or face was shown: that never
--    leaves the device. A row works only at the credential revision and the epoch
--    it was made at.
CREATE TABLE central_identity.sign_in_devices (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    account_id uuid NOT NULL REFERENCES central_identity.accounts(id) ON DELETE CASCADE,
    epoch bigint NOT NULL CHECK (epoch > 0),
    credential_revision bigint NOT NULL CHECK (credential_revision > 0),
    public_key bytea NOT NULL CHECK (octet_length(public_key) = 32),
    half bytea NOT NULL CHECK (octet_length(half) = 73),
    -- What its holder calls it, shown to nobody else.
    label text NOT NULL CHECK (octet_length(label) BETWEEN 1 AND 64),
    platform text NOT NULL CHECK (platform IN ('android', 'macos', 'windows', 'other')),
    created_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp(),
    -- NULL until it signed in.
    last_used_at timestamptz,
    CONSTRAINT sign_in_device_use CHECK (last_used_at IS NULL OR last_used_at >= created_at),
    -- What a session names its device by: its own account's, never another's.
    CONSTRAINT sign_in_device_owner UNIQUE (account_id, id),
    CONSTRAINT sign_in_device_key UNIQUE (account_id, public_key)
);
REVOKE ALL ON central_identity.sign_in_devices FROM PUBLIC;

-- 2. The session a device made. It is the installed client's, it goes with its
--    device whatever removes that, and it says of itself that no password was
--    proven for it: its proof is the first second of 1970, so every reading of a
--    proof's age, also one written later or by the release before, finds none
--    that is recent. Its twelve hours count from its creation.
ALTER TABLE central_identity.sessions ADD COLUMN device uuid;
ALTER TABLE central_identity.sessions ADD CONSTRAINT session_device
    FOREIGN KEY (account_id, device)
    REFERENCES central_identity.sign_in_devices(account_id, id) ON DELETE CASCADE;
CREATE INDEX sessions_device ON central_identity.sessions(device) WHERE device IS NOT NULL;
ALTER TABLE central_identity.sessions ADD CONSTRAINT session_device_unproven CHECK (
    device IS NULL
    OR (kind = 'native' AND runner_token IS NULL
        AND proven_at IS NOT DISTINCT FROM timestamptz '1970-01-01 00:00:00+00')
);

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
         AND expires_at <= CASE WHEN device IS NULL THEN COALESCE(proven_at, created_at)
                                ELSE created_at END + interval '12 hours')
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

-- 3. A new credential revision (a password change, either reset, an invalidated
--    move) removes every device of the account, whichever statement and whichever
--    release made it; a deleted account takes them with it. The locks come in the
--    order of migration 000072: the account (held), its sessions, the streams by
--    origin, then the rows. The name puts this after `account_credential_ends_play`,
--    which by then holds every stream of both.
CREATE FUNCTION central_identity.end_account_devices() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog AS $$
BEGIN
    IF EXISTS (SELECT 1 FROM central_identity.sign_in_devices d WHERE d.account_id = NEW.id) THEN
        PERFORM 1 FROM central_identity.sessions s
        WHERE s.account_id = NEW.id ORDER BY s.digest FOR UPDATE;
        PERFORM 1 FROM central_identity.gateway_streams t
        WHERE t.origin IN (SELECT i.stream FROM central_identity.gateway_sids i
            JOIN central_identity.sessions s ON s.digest = i.session_digest
            WHERE s.account_id = NEW.id)
        ORDER BY t.origin FOR NO KEY UPDATE;
        DELETE FROM central_identity.sign_in_devices d WHERE d.account_id = NEW.id;
    END IF;
    RETURN NULL;
END;
$$;
REVOKE ALL ON FUNCTION central_identity.end_account_devices() FROM PUBLIC;
CREATE TRIGGER account_credential_ends_sign_in_devices
    AFTER UPDATE OF credential, credential_revision, vault_epoch ON central_identity.accounts
    FOR EACH ROW WHEN (OLD.credential_revision IS DISTINCT FROM NEW.credential_revision
        OR OLD.vault_epoch IS DISTINCT FROM NEW.vault_epoch
        OR NEW.credential IS NULL)
    EXECUTE FUNCTION central_identity.end_account_devices();
