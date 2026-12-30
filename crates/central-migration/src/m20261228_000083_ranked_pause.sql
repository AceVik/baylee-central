-- While it stands, Central makes no new ranked match (docs/gateways/ranked.md §"While an
-- update waits"). The installer of a new Central asks for it when matches have
-- kept an update waiting for half an hour, and for the moment before it stops
-- Central; it writes as the migration's login, and the runtime only reads.
--
-- One row or none. It ends by itself: the installer asks for minutes and asks
-- again, so one that dies leaves nothing behind.
CREATE TABLE central_identity.ranked_pause (
    one boolean PRIMARY KEY DEFAULT true CHECK (one),
    paused_until timestamptz NOT NULL
);
REVOKE ALL ON central_identity.ranked_pause FROM PUBLIC;
