-- How an administrator sets an AI player up (docs/play/ai-setup.md section 11):
-- its decks, the prompt for a language model, what such a model may change in
-- its own decks, and what its runner reports. Only new tables: a binary from
-- before this migration never reads them, and an AI without a row here plays
-- the decks on its runner's machine, as before.
--
-- created_by, changed_by: the administrator, for as long as that account
-- exists and three years at most, as the audit keeps it (the operator's sweep
-- clears them); NULL also for the operator, and for the model itself where a
-- version says so.
CREATE TABLE central_identity.ai_setups (
    account_id uuid PRIMARY KEY REFERENCES central_identity.ai_players(account_id) ON DELETE CASCADE,
    -- raised by every change, so that a runner sees whether it read the last
    revision bigint NOT NULL DEFAULT 1 CHECK (revision > 0),
    -- what a language model may change in its decks; NULL allows nothing
    cards_per_day smallint CHECK (cards_per_day BETWEEN 1 AND 20),
    colours text CHECK (colours ~ '^W?U?B?R?G?$' AND colours <> ''),
    card_sets jsonb NOT NULL DEFAULT '[]' CHECK (pg_catalog.jsonb_typeof(card_sets) = 'array'
        AND pg_catalog.jsonb_array_length(card_sets) <= 64),
    forbidden jsonb NOT NULL DEFAULT '[]' CHECK (pg_catalog.jsonb_typeof(forbidden) = 'array'
        AND pg_catalog.jsonb_array_length(forbidden) <= 64),
    -- what the runner last read and reported
    read_revision bigint,
    read_at timestamptz,
    problem text CHECK (problem ~ '^[a-z_]{1,32}$'),
    problem_at timestamptz,
    CONSTRAINT ai_setup_read CHECK ((read_revision IS NULL) = (read_at IS NULL)),
    CONSTRAINT ai_setup_problem CHECK (problem IS NULL OR problem_at IS NOT NULL)
);
REVOKE ALL ON central_identity.ai_setups FROM PUBLIC;

-- One deck of an AI in one format. A removed deck stays, so that a match
-- under way still finds its list and a played deck keeps its history.
CREATE TABLE central_identity.ai_decks (
    id uuid PRIMARY KEY DEFAULT pg_catalog.uuidv7(),
    account_id uuid NOT NULL REFERENCES central_identity.ai_players(account_id) ON DELETE CASCADE,
    format text NOT NULL CHECK (format IN ('standard', 'highlander', 'commander')),
    name text NOT NULL CHECK (pg_catalog.char_length(name) BETWEEN 1 AND 60
        AND name !~ '[[:cntrl:]]' AND name = pg_catalog.btrim(name)),
    -- the version in force
    version integer NOT NULL DEFAULT 1 CHECK (version > 0),
    in_draw boolean NOT NULL DEFAULT true,
    created_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp(),
    created_by uuid REFERENCES central_identity.accounts(id) ON DELETE SET NULL,
    removed_at timestamptz
);
CREATE INDEX ai_decks_account ON central_identity.ai_decks(account_id, format) WHERE removed_at IS NULL;
REVOKE ALL ON central_identity.ai_decks FROM PUBLIC;

-- Every version of a deck, never changed; only the runner's check of one is
-- written later. Taking a change back writes the older cards as a new version.
CREATE TABLE central_identity.ai_deck_versions (
    deck_id uuid NOT NULL REFERENCES central_identity.ai_decks(id) ON DELETE CASCADE,
    version integer NOT NULL CHECK (version > 0),
    cards jsonb NOT NULL CHECK (pg_catalog.jsonb_typeof(cards) = 'array'
        AND pg_catalog.jsonb_array_length(cards) BETWEEN 1 AND 250),
    -- cards moved against the version before
    moved integer NOT NULL CHECK (moved >= 0),
    author text NOT NULL CHECK (author IN ('administrator', 'model')),
    changed_by uuid REFERENCES central_identity.accounts(id) ON DELETE SET NULL,
    note text CHECK (pg_catalog.char_length(note) BETWEEN 1 AND 600 AND note !~ '[[:cntrl:]]'),
    created_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp(),
    checked_at timestamptz,
    commitment bytea CHECK (octet_length(commitment) = 32),
    -- the last commitments it had before, for a match that began with one
    earlier bytea[] NOT NULL DEFAULT '{}' CHECK (pg_catalog.cardinality(earlier) <= 8),
    problems jsonb CHECK (pg_catalog.jsonb_typeof(problems) = 'array'
        AND pg_catalog.jsonb_array_length(problems) BETWEEN 1 AND 8),
    PRIMARY KEY (deck_id, version),
    -- not checked, passed or refused, never two of them
    CONSTRAINT ai_deck_checked CHECK (
        pg_catalog.num_nonnulls(commitment, problems) = CASE WHEN checked_at IS NULL THEN 0 ELSE 1 END)
);
REVOKE ALL ON central_identity.ai_deck_versions FROM PUBLIC;

-- The prompt for a language model, by version; the newest counts, and one
-- without text means none.
CREATE TABLE central_identity.ai_guidance (
    account_id uuid NOT NULL REFERENCES central_identity.ai_players(account_id) ON DELETE CASCADE,
    version integer NOT NULL CHECK (version > 0),
    body text CHECK (pg_catalog.char_length(body) BETWEEN 1 AND 4000),
    changed_by uuid REFERENCES central_identity.accounts(id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp(),
    PRIMARY KEY (account_id, version)
);
REVOKE ALL ON central_identity.ai_guidance FROM PUBLIC;

-- The decks behind an offer, by commitment. ai_offers.commitment holds the
-- one drawn for the next match, which fill-in and the carousel read as
-- before; an offer of an older runner has no row here and keeps its deck.
CREATE TABLE central_identity.ai_offer_decks (
    account_id uuid NOT NULL,
    format text NOT NULL,
    commitment bytea NOT NULL CHECK (octet_length(commitment) = 32),
    PRIMARY KEY (account_id, format, commitment),
    FOREIGN KEY (account_id, format)
        REFERENCES central_identity.ai_offers(account_id, format) ON DELETE CASCADE
);
REVOKE ALL ON central_identity.ai_offer_decks FROM PUBLIC;

-- The minds an AI's runner can fly, for the choice at an AI's creation.
CREATE TABLE central_identity.ai_minds (
    account_id uuid NOT NULL REFERENCES central_identity.ai_players(account_id) ON DELETE CASCADE,
    profile text NOT NULL CHECK (profile ~ '^(house|model|net):[a-z0-9_.-]{1,48}$'
        AND profile <> 'house:seer'),
    seen_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp(),
    PRIMARY KEY (account_id, profile)
);
REVOKE ALL ON central_identity.ai_minds FROM PUBLIC;

-- Ready-made decks of the runners' build that passed the host's check, each
-- kept by the AI whose runner named it first. A deck made from one is a copy
-- of its own.
CREATE TABLE central_identity.ai_templates (
    format text NOT NULL CHECK (format IN ('standard', 'highlander', 'commander')),
    source text NOT NULL CHECK (source IN ('house', 'template')),
    key text NOT NULL CHECK (key ~ '^[a-z0-9_.-]{1,64}$'),
    name text NOT NULL CHECK (pg_catalog.char_length(name) BETWEEN 1 AND 60 AND name !~ '[[:cntrl:]]'),
    cards jsonb NOT NULL CHECK (pg_catalog.jsonb_typeof(cards) = 'array'
        AND pg_catalog.jsonb_array_length(cards) BETWEEN 1 AND 250),
    account_id uuid NOT NULL REFERENCES central_identity.ai_players(account_id) ON DELETE CASCADE,
    seen_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp(),
    PRIMARY KEY (format, source, key)
);
REVOKE ALL ON central_identity.ai_templates FROM PUBLIC;
