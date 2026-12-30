-- The title a seat gives its deck for the table (docs/gateways/ranked.md, "A deck at
-- the table"): display text between the two seats of one live match. No
-- rating, search or board reads it. A table of its own and no new column on
-- `ranked_matches`: the startup check of the service before this migration
-- names every column that the runtime may update there, so a right on a new
-- one would keep that service, the deploy hook's way back, from starting.
-- The runtime adds a seat's title once and can neither change nor remove it.
CREATE TABLE central_identity.ranked_table_titles (
    match_id uuid NOT NULL REFERENCES central_identity.ranked_matches(id) ON DELETE CASCADE,
    seat smallint NOT NULL CHECK (seat IN (0, 1)),
    title text NOT NULL CHECK (pg_catalog.octet_length(title) BETWEEN 1 AND 128
        AND title !~ '[[:cntrl:]]' AND title = pg_catalog.btrim(title)),
    PRIMARY KEY (match_id, seat)
);
REVOKE ALL ON central_identity.ranked_table_titles FROM PUBLIC;

-- The update that ends a match removes its titles, whoever makes it: a
-- settlement, a timeout, an operator's void, or a service from before this
-- migration, which holds no right on the table. Hence SECURITY DEFINER.
CREATE FUNCTION central_identity.retire_ranked_titles() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog AS $$
BEGIN
    DELETE FROM central_identity.ranked_table_titles WHERE match_id = NEW.id;
    RETURN NULL;
END
$$;
REVOKE ALL ON FUNCTION central_identity.retire_ranked_titles() FROM PUBLIC;
CREATE TRIGGER retire_ranked_titles AFTER UPDATE OF state ON central_identity.ranked_matches
FOR EACH ROW WHEN (OLD.state IS DISTINCT FROM NEW.state AND NEW.state NOT IN ('reserved', 'playing'))
EXECUTE FUNCTION central_identity.retire_ranked_titles();
