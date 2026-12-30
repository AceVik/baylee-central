-- What the administration's sums cannot find again later (owner, 26.12.2026;
-- docs/administration.md section "From the game client (25 December 2026)"):
-- how long a person waited for a ranked match, whose ticket is deleted a day
-- after it ended, and how many chat messages were taken or refused, which
-- nothing keeps.
--
-- A wait is written with its match, goes with it and is never changed. An AI
-- player waits for nobody (null), and a match from before this has no row. A
-- table of its own: a new column of `ranked_matches` the runtime may write is a
-- right the previous release does not know, and its start would refuse it.
CREATE TABLE central_identity.ranked_waits (
    match_id uuid PRIMARY KEY REFERENCES central_identity.ranked_matches(id) ON DELETE CASCADE,
    waited_a integer CHECK (waited_a >= 0),
    waited_b integer CHECK (waited_b >= 0)
);
REVOKE ALL ON central_identity.ranked_waits FROM PUBLIC;

-- One row for each day and each answer to a message: `sent`, or the error its
-- sender was told. Never who wrote, to whom, or what.
CREATE TABLE central_identity.chat_days (
    day date NOT NULL,
    answer text NOT NULL CHECK (answer ~ '^[a-z_]{1,20}$'),
    messages bigint NOT NULL CHECK (messages > 0),
    PRIMARY KEY (day, answer)
);
REVOKE ALL ON central_identity.chat_days FROM PUBLIC;
