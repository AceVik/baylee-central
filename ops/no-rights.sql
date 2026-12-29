-- Takes everything from Central's roles that ops/grants.sql ever gave them, as
-- `central_migrator`, which owns the schemas. The installer runs it before the
-- grants of the release it goes back to (docs/operations.md §"Updates from
-- signed packages"): what the newer release was given on top would keep the
-- one before from starting, whose check wants exactly its own rights. The
-- release pipeline tries the same on a throwaway database. Revoking on a
-- table takes its columns' rights along.
DO $before$
DECLARE
  one record;
BEGIN
  FOR one IN
    SELECT s.nspname AS place, r.rolname AS role
      FROM pg_catalog.pg_namespace s, pg_catalog.pg_roles r
     WHERE s.nspname IN ('central_identity', 'central_legacy')
       AND r.rolname IN ('central_runtime', 'central_legacy')
  LOOP
    EXECUTE pg_catalog.format('REVOKE ALL ON ALL TABLES IN SCHEMA %I FROM %I', one.place, one.role);
    EXECUTE pg_catalog.format('REVOKE ALL ON ALL SEQUENCES IN SCHEMA %I FROM %I', one.place, one.role);
    EXECUTE pg_catalog.format('REVOKE ALL ON ALL ROUTINES IN SCHEMA %I FROM %I', one.place, one.role);
    EXECUTE pg_catalog.format('REVOKE ALL ON SCHEMA %I FROM %I', one.place, one.role);
  END LOOP;
END
$before$;
