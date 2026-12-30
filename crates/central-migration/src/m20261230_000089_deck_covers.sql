-- The revision survives a withdrawal. A delayed upload must not republish
-- an old list after the profile has been opened again.
CREATE TABLE central_identity.deck_cover_lists (
    account_id uuid PRIMARY KEY REFERENCES central_identity.accounts ON DELETE CASCADE,
    revision bigint NOT NULL CHECK (revision > 0)
);

CREATE TABLE central_identity.deck_covers (
    account_id uuid NOT NULL REFERENCES central_identity.deck_cover_lists ON DELETE CASCADE,
    position smallint NOT NULL CHECK (position BETWEEN 1 AND 100),
    local_id uuid NOT NULL CHECK (pg_catalog.uuid_extract_version(local_id) IS NOT DISTINCT FROM 7),
    version bytea,
    name text NOT NULL CHECK (octet_length(name) BETWEEN 1 AND 128 AND name = btrim(name) AND name !~ '[[:cntrl:]]'),
    format text NOT NULL CHECK (format COLLATE "C" ~ '^[a-z0-9-]{1,24}$'),
    colours smallint NOT NULL CHECK (colours BETWEEN 0 AND 31),
    commander uuid,
    partner uuid,
    printing uuid,
    last_played integer CHECK (last_played BETWEEN 0 AND 2932896),
    PRIMARY KEY (account_id,position),
    UNIQUE (account_id,local_id),
    CHECK (version IS NULL OR (format IN ('standard','highlander','commander')
        AND octet_length(version) = 32 AND version <> decode(repeat('00',32),'hex'))),
    CHECK (commander IS NULL OR pg_catalog.uuid_extract_version(commander) IS NOT DISTINCT FROM 4),
    CHECK (partner IS NULL OR (commander IS NOT NULL AND commander<>partner AND pg_catalog.uuid_extract_version(partner) IS NOT DISTINCT FROM 4)),
    CHECK (printing IS NULL OR pg_catalog.uuid_extract_version(printing) IS NOT DISTINCT FROM 4)
);

-- Also runs for changes made by a service predating these tables.
CREATE FUNCTION central_identity.withdraw_deck_covers() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog AS $$
BEGIN
    INSERT INTO central_identity.deck_cover_lists AS l (account_id,revision)
        VALUES (NEW.id,1)
        ON CONFLICT (account_id) DO UPDATE SET revision=l.revision+1;
    DELETE FROM central_identity.deck_covers WHERE account_id=NEW.id;
    RETURN NULL;
END;
$$;
REVOKE ALL ON FUNCTION central_identity.withdraw_deck_covers() FROM PUBLIC;
CREATE TRIGGER hide_profile_covers AFTER UPDATE OF public_profile ON central_identity.accounts
    FOR EACH ROW WHEN (OLD.public_profile AND NOT NEW.public_profile)
    EXECUTE FUNCTION central_identity.withdraw_deck_covers();

REVOKE ALL ON central_identity.deck_covers, central_identity.deck_cover_lists FROM PUBLIC;
