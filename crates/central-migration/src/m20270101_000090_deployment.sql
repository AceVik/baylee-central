-- Which of the two deployments this database belongs to (docs/operations.md
-- §"Running staging"). The runner writes the one row in the transaction that
-- creates the table: a new database takes what the operator's document says, one
-- that was there before is live's. Nothing changes it afterwards, a dump carries it,
-- and whoever opens the database with a document of the other deployment stops.
CREATE TABLE central_identity.deployment (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    name text NOT NULL CHECK (name IN ('live', 'staging')),
    recorded_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp()
);
REVOKE ALL ON central_identity.deployment FROM PUBLIC;

-- Everybody who reaches the schema may ask: the service and each importer compare before
-- they begin, and the name of a deployment is no secret. A function and no right on the
-- table, because the importers, those of earlier releases too, refuse a login that may
-- read any table besides their own.
CREATE FUNCTION central_identity.which_deployment() RETURNS text
LANGUAGE sql STABLE SECURITY DEFINER SET search_path = pg_catalog AS $$
    SELECT name FROM central_identity.deployment
$$;
REVOKE ALL ON FUNCTION central_identity.which_deployment() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION central_identity.which_deployment() TO PUBLIC;
