-- A seat may publish its deck's display title to the other seat for the
-- lifetime of this match. The existing deck columns hold only rating pools.
ALTER TABLE central_identity.ranked_matches
    ADD COLUMN title_a text CHECK (pg_catalog.octet_length(title_a) BETWEEN 1 AND 128
        AND title_a !~ '[[:cntrl:]]' AND title_a = pg_catalog.btrim(title_a)),
    ADD COLUMN title_b text CHECK (pg_catalog.octet_length(title_b) BETWEEN 1 AND 128
        AND title_b !~ '[[:cntrl:]]' AND title_b = pg_catalog.btrim(title_b)),
    ADD CONSTRAINT ranked_titles_live CHECK (state IN ('reserved','playing')
        OR (title_a IS NULL AND title_b IS NULL));

-- A settlement, timeout or operator void can also come from an older writer.
-- Clear the titles in the same row update, before the live-state constraint.
CREATE FUNCTION central_identity.retire_ranked_titles() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
BEGIN
    NEW.title_a := NULL;
    NEW.title_b := NULL;
    RETURN NEW;
END
$$;
REVOKE ALL ON FUNCTION central_identity.retire_ranked_titles() FROM PUBLIC;
CREATE TRIGGER retire_ranked_titles BEFORE UPDATE OF state ON central_identity.ranked_matches
FOR EACH ROW WHEN (OLD.state IS DISTINCT FROM NEW.state AND NEW.state NOT IN ('reserved','playing'))
EXECUTE FUNCTION central_identity.retire_ranked_titles();
