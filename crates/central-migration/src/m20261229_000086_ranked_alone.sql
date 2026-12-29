-- A replicated ranked match that goes on with one host while the other stays
-- away (docs/ranked.md §"When one host stays away").
--
-- One row is one stretch. An open row of the match's current generation is that
-- host's right to certify by itself; a new generation ends the right, whatever
-- the row says. A closed row says up to where: from `until_position` on the
-- match needed two hosts again, or another row goes on from there. A row still
-- open when the match has ended says that one host confirmed its end.
--
-- The rows stay as long as the match does: they are its record of how it was
-- confirmed. They hold a host and positions, nothing about the players.
CREATE TABLE central_identity.ranked_alone (
    match_id uuid NOT NULL REFERENCES central_identity.ranked_matches(id) ON DELETE CASCADE,
    generation bigint NOT NULL CHECK (generation > 0),
    host_id uuid NOT NULL,
    from_position bigint NOT NULL CHECK (from_position BETWEEN 0 AND 4096),
    until_position bigint CHECK (until_position BETWEEN from_position AND 4096),
    began_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp(),
    PRIMARY KEY (match_id, generation)
);
CREATE UNIQUE INDEX ranked_alone_open ON central_identity.ranked_alone(match_id)
    WHERE until_position IS NULL;
REVOKE ALL ON central_identity.ranked_alone FROM PUBLIC;
