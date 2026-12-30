-- A replicated ranked match that goes on with one host while the other stays
-- away (docs/gateways/ranked.md §"When one host stays away").
--
-- One row is one stretch. An open row of the match's current generation is that
-- host's right to certify by itself; a new generation ends the right, whatever
-- the row says. A closed row says up to where: from `until_position` on the
-- match needed two hosts again, or another row goes on from there. A row still
-- open when the match has ended says that one host confirmed its end. A match
-- can be on one host twice in the same generation, so the row has its own key.
--
-- The rows stay as long as the match does: they are its record of how it was
-- confirmed. They hold a host and positions, nothing about the players.
CREATE TABLE central_identity.ranked_alone (
    match_id uuid NOT NULL REFERENCES central_identity.ranked_matches(id) ON DELETE CASCADE,
    id uuid NOT NULL DEFAULT pg_catalog.uuidv7(),
    generation bigint NOT NULL CHECK (generation > 0),
    host_id uuid NOT NULL,
    from_position bigint NOT NULL CHECK (from_position BETWEEN 0 AND 4096),
    until_position bigint CHECK (until_position BETWEEN from_position AND 4096),
    began_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp(),
    PRIMARY KEY (match_id, id)
);
CREATE UNIQUE INDEX ranked_alone_open ON central_identity.ranked_alone(match_id)
    WHERE until_position IS NULL;
REVOKE ALL ON central_identity.ranked_alone FROM PUBLIC;

-- Which host a match that was being played had to stop for, once for each time:
-- it was gone, it left an input without its vote, or its approval had lapsed.
-- A host that has done so three times has no place in that match any more
-- (docs/gateways/ranked.md §"A host that keeps the match waiting"). `shared` is a stop
-- for both at once, which counts only until the match has moved on. A player's
-- host that contradicted `against_id`, Central's own gateway, is out the first
-- time. The rows go with the match and say nothing about the players.
CREATE TABLE central_identity.ranked_stops (
    match_id uuid NOT NULL REFERENCES central_identity.ranked_matches(id) ON DELETE CASCADE,
    id uuid NOT NULL DEFAULT pg_catalog.uuidv7(),
    host_id uuid NOT NULL,
    generation bigint NOT NULL CHECK (generation > 0),
    position bigint NOT NULL CHECK (position BETWEEN 0 AND 4096),
    shared boolean NOT NULL,
    cause text NOT NULL CHECK (cause IN ('gone','unapproved','late','disagreed')),
    against_id uuid,
    stopped_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp(),
    PRIMARY KEY (match_id, id),
    CHECK ((cause='disagreed') = (against_id IS NOT NULL))
);
REVOKE ALL ON central_identity.ranked_stops FROM PUBLIC;

-- Since when a host waits for the other one's vote. The value for the votes that
-- are there is the same for all of them, so the table is not rewritten.
ALTER TABLE central_identity.ranked_witnesses
    ADD COLUMN voted_at timestamptz NOT NULL DEFAULT pg_catalog.statement_timestamp();
