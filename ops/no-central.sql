-- `baylee_central` must be Central's database alone: whatever the login owns in
-- it goes, another program's tables too.
--
-- Takes everything of Central's out of the database before a dump goes back in
-- (`central-deploy restore`), as `central_migrator`. It names nothing: a release
-- that failed may have made a schema this file has never heard of, and what is
-- left of it would be in the way of the next one. Whatever the login owns is
-- Central's, and all of it is in a dump. In `public` that is the history of the
-- migrations.
DO $before$
DECLARE
  one record;
BEGIN
  FOR one IN
    SELECT s.nspname AS place
      FROM pg_catalog.pg_namespace s
     WHERE pg_catalog.pg_get_userbyid(s.nspowner) = current_user
       AND s.nspname <> 'public'
       AND pg_catalog.left(s.nspname, 3) <> 'pg_'
  LOOP
    EXECUTE pg_catalog.format('DROP SCHEMA %I CASCADE', one.place);
  END LOOP;
  FOR one IN
    SELECT t.tablename AS name
      FROM pg_catalog.pg_tables t
     WHERE t.schemaname = 'public' AND t.tableowner = current_user
  LOOP
    EXECUTE pg_catalog.format('DROP TABLE public.%I CASCADE', one.name);
  END LOOP;
END
$before$;
