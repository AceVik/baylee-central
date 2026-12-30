-- Countries in the administration (docs/administration.md, "Countries (18
-- December 2026)"; the owner's decision of 18.12.2026): how many
-- registrations and password sign-ins came from each country in a month.
-- Central's listener looks the country up from the address a request came
-- from and lets only its two letters in; no address is stored or logged, no
-- row names an account, and nothing is counted by the day. `ZZ` is an
-- unknown country. The runtime adds to a month's count and changes nothing
-- else; the operator's sweep deletes months older than 25 (the running one
-- among them).
CREATE TABLE central_identity.country_counts (
    month date NOT NULL CHECK (pg_catalog.date_part('day', month) = 1),
    country text NOT NULL CHECK (country COLLATE "C" ~ '^[A-Z]{2}$'),
    event text NOT NULL CHECK (event IN ('registration', 'sign_in')),
    count integer NOT NULL CHECK (count >= 1),
    PRIMARY KEY (month, country, event)
);
REVOKE ALL ON central_identity.country_counts FROM PUBLIC;
