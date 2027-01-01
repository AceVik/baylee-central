-- Count each published file through the acknowledgement of its removal.
-- The cumulative count also covers publications since a disk sample.
CREATE TABLE central_identity.media_space (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    stored bigint NOT NULL CHECK (stored >= 0),
    published bigint NOT NULL DEFAULT 0 CHECK (published >= 0)
);
INSERT INTO central_identity.media_space(stored)
    SELECT coalesce(sum(bytes),0) FROM (
        SELECT bytes FROM central_identity.chat_media
        UNION ALL SELECT bytes FROM central_identity.media_unlink
    ) files;

CREATE FUNCTION central_identity.count_media() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog AS $$
BEGIN
    IF TG_OP='INSERT' THEN
        UPDATE central_identity.media_space
            SET stored=stored+NEW.bytes, published=published+NEW.bytes;
    ELSE
        UPDATE central_identity.media_space SET stored=stored-OLD.bytes;
    END IF;
    RETURN NULL;
END $$;
REVOKE ALL ON FUNCTION central_identity.count_media() FROM PUBLIC;
CREATE TRIGGER count_publication AFTER INSERT ON central_identity.chat_media
    FOR EACH ROW EXECUTE FUNCTION central_identity.count_media();
CREATE TRIGGER count_removal AFTER DELETE ON central_identity.media_unlink
    FOR EACH ROW EXECUTE FUNCTION central_identity.count_media();

-- Filing limits have no report reference. Only the original carries a
-- uniqueness check, independent of the desk's random reporter reference.
CREATE TABLE central_identity.media_report_starts (
    account uuid NOT NULL REFERENCES central_identity.accounts(id) ON DELETE CASCADE,
    started timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (account, started)
);
CREATE INDEX media_report_time ON central_identity.media_report_starts(started);
CREATE TABLE central_identity.media_report_days (
    account uuid NOT NULL REFERENCES central_identity.accounts(id) ON DELETE CASCADE,
    day date NOT NULL,
    bytes bigint NOT NULL CHECK (bytes > 0),
    PRIMARY KEY (account, day)
);
CREATE INDEX media_report_day ON central_identity.media_report_days(day);
CREATE TABLE central_identity.media_reported (
    original uuid NOT NULL REFERENCES central_identity.chat_media(id) ON DELETE CASCADE,
    fingerprint bytea NOT NULL CHECK (octet_length(fingerprint)=32),
    PRIMARY KEY (original, fingerprint)
);
REVOKE ALL ON central_identity.media_space, central_identity.media_report_starts,
    central_identity.media_report_days, central_identity.media_reported FROM PUBLIC;
