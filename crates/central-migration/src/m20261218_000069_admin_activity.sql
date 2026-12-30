-- The administration's statistics (docs/administration.md, "Statistics (18
-- December 2026)"; the owner's decision of 18.12.2026): how many people
-- were active, kept as counts by the operator's daily sweep, since Central
-- keeps only an account's last password sign-in (accounts.last_sign_in_at)
-- and so cannot say afterwards how many signed in on a day long past.
-- Counts only: no account, no id, no name, nothing a count could be traced
-- back by. AI players have no password and are never counted. Both tables
-- are written by the sweep alone, under the migrator login; the runtime
-- reads them and writes nothing. The sweep deletes rows older than 25
-- months.
--
-- One row per UTC day the sweep ran: the people with a password sign-in in
-- the 24 hours and in the 7 days before it.
CREATE TABLE central_identity.activity_days (
    day date PRIMARY KEY,
    daily integer NOT NULL CHECK (daily >= 0),
    weekly integer NOT NULL CHECK (weekly >= daily)
);
REVOKE ALL ON central_identity.activity_days FROM PUBLIC;

-- Retention: of the people whose account was created in the week `cohort`,
-- how many signed in with their password during the week `week` (both
-- Mondays, UTC). Each sweep of a week counts those whose last sign-in falls
-- in it so far, and a count only grows within its week.
CREATE TABLE central_identity.activity_weeks (
    cohort date NOT NULL CHECK (pg_catalog.date_part('isodow', cohort) = 1),
    week date NOT NULL CHECK (pg_catalog.date_part('isodow', week) = 1 AND week >= cohort),
    accounts integer NOT NULL CHECK (accounts >= 0),
    PRIMARY KEY (cohort, week)
);
REVOKE ALL ON central_identity.activity_weeks FROM PUBLIC;
