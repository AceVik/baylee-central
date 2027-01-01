-- Admission allocates the ID. No file is readable until publication.
CREATE TABLE central_identity.media_starts (
    id uuid PRIMARY KEY DEFAULT pg_catalog.uuidv7() CHECK (pg_catalog.uuid_extract_version(id) IS NOT DISTINCT FROM 7),
    owner uuid NOT NULL REFERENCES central_identity.accounts(id) ON DELETE CASCADE,
    bytes integer NOT NULL CHECK (bytes BETWEEN 1 AND 67108864),
    started timestamptz NOT NULL DEFAULT clock_timestamp(),
    active boolean NOT NULL DEFAULT true
);
CREATE INDEX media_starts_owner ON central_identity.media_starts(owner, started);
CREATE INDEX media_starts_time ON central_identity.media_starts(started);
CREATE INDEX media_starts_active ON central_identity.media_starts(owner) WHERE active;

CREATE TABLE central_identity.chat_media (
    id uuid PRIMARY KEY CHECK (pg_catalog.uuid_extract_version(id) IS NOT DISTINCT FROM 7),
    owner uuid NOT NULL REFERENCES central_identity.accounts(id) ON DELETE CASCADE,
    kind smallint NOT NULL CHECK (kind BETWEEN 1 AND 3),
    bytes integer NOT NULL CHECK (bytes BETWEEN 1 AND 67108864),
    sha256 bytea NOT NULL CHECK (octet_length(sha256)=32),
    access_hash bytea NOT NULL CHECK (octet_length(access_hash)=32),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    expires timestamptz NOT NULL CHECK (expires > created_at)
);
CREATE INDEX media_owner ON central_identity.chat_media(owner,id);
CREATE INDEX media_expires ON central_identity.chat_media(expires);

-- Deletion, including account erasure, leaves only an unlink job.
CREATE TABLE central_identity.media_unlink (
    id uuid PRIMARY KEY,
    bytes integer NOT NULL CHECK (bytes BETWEEN 1 AND 67108864)
);
CREATE FUNCTION central_identity.queue_media_unlink() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog AS $$
BEGIN
    INSERT INTO central_identity.media_unlink(id,bytes) VALUES (OLD.id,OLD.bytes) ON CONFLICT DO NOTHING;
    RETURN NULL;
END $$;
REVOKE ALL ON FUNCTION central_identity.queue_media_unlink() FROM PUBLIC;
CREATE TRIGGER media_unlink AFTER DELETE ON central_identity.chat_media
    FOR EACH ROW EXECUTE FUNCTION central_identity.queue_media_unlink();

CREATE TABLE central_identity.media_days (
    day date NOT NULL,
    kind smallint NOT NULL CHECK (kind BETWEEN 1 AND 3),
    uploads bigint NOT NULL CHECK (uploads >= 0),
    refusals bigint NOT NULL CHECK (refusals >= 0),
    PRIMARY KEY (day,kind)
);

-- A copy offered for review has the report's lifetime, independent of the original.
CREATE TABLE central_identity.media_reports (
    report_id uuid PRIMARY KEY REFERENCES central_identity.reports(id) ON DELETE CASCADE,
    original uuid REFERENCES central_identity.chat_media(id) ON DELETE SET NULL,
    kind smallint NOT NULL CHECK (kind BETWEEN 1 AND 3),
    bytes integer CHECK (bytes BETWEEN 1 AND 4194304),
    sha256 bytea CHECK (octet_length(sha256)=32),
    submitter bytea CHECK (octet_length(submitter)=32),
    evidence bytea CHECK (octet_length(evidence) BETWEEN 1 AND 4194304),
    CHECK ((bytes IS NULL) = (sha256 IS NULL)),
    CHECK ((bytes IS NOT NULL) = (submitter IS NOT NULL OR evidence IS NOT NULL))
);
CREATE INDEX media_reports_original ON central_identity.media_reports(original);
REVOKE ALL ON central_identity.media_starts, central_identity.chat_media,
    central_identity.media_unlink, central_identity.media_days, central_identity.media_reports FROM PUBLIC;

-- A single source for the report desk's ordinary per-source budget.
CREATE TABLE central_identity.media_desk (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    id uuid NOT NULL UNIQUE DEFAULT pg_catalog.uuidv7()
);
INSERT INTO central_identity.media_desk DEFAULT VALUES;
REVOKE ALL ON central_identity.media_desk FROM PUBLIC;
