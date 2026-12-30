-- League AIs (docs/play/ai-setup.md section 13): language models that play in one
-- of the upper leagues, which models may, how many an administrator wants
-- there, and what may be spent on them. No key and no sign-in is kept here:
-- those stay in the key store beside the runner.
--
-- Leagues count as the ladder does: 6 Platinum, 7 Diamond, 8 Master,
-- 9 Grandmaster, 10 Champion. changed_by as in 000076.

-- The language models. A model's ID is exactly what its provider calls it.
CREATE TABLE central_identity.ai_models (
    key text PRIMARY KEY CHECK (key ~ '^[a-z0-9_.-]{1,40}$'),
    provider text NOT NULL CHECK (provider IN ('anthropic', 'openai', 'google', 'deepseek', 'mistral')),
    model text NOT NULL CHECK (model ~ '^[a-z0-9_.-]{1,64}$'),
    label text NOT NULL CHECK (pg_catalog.char_length(label) BETWEEN 1 AND 40
        AND label !~ '[[:cntrl:]]' AND label = pg_catalog.btrim(label)),
    from_league smallint NOT NULL CHECK (from_league BETWEEN 6 AND 10),
    -- the ways to reach it, tried in this order
    paths text NOT NULL CHECK (paths IN ('subscription', 'key', 'subscription,key', 'key,subscription')),
    -- whether new AIs may take it
    plays boolean NOT NULL DEFAULT true,
    -- its turn to finish another AI's match when that one's own model has no
    -- way left; NULL never does
    substitute smallint CHECK (substitute BETWEEN 1 AND 32),
    changed_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp(),
    changed_by uuid REFERENCES central_identity.accounts(id) ON DELETE SET NULL
);
REVOKE ALL ON central_identity.ai_models FROM PUBLIC;
INSERT INTO central_identity.ai_models (key, provider, model, label, from_league, paths, plays, substitute) VALUES
    ('terra', 'openai', 'gpt-6.1-terra', 'GPT Terra', 6, 'subscription,key', true, 2),
    ('haiku', 'anthropic', 'claude-haiku-5-5', 'Claude Haiku', 6, 'subscription,key', true, 1),
    ('helium', 'google', 'gemini-helium', 'Gemini Helium', 6, 'key', true, 3),
    ('sol', 'openai', 'gpt-6.2-sol', 'GPT Sol', 8, 'subscription,key', true, NULL),
    ('sonnet', 'anthropic', 'claude-sonnet-5-6', 'Claude Sonnet', 8, 'subscription,key', true, NULL),
    ('neon', 'google', 'gemini-4-neon', 'Gemini Neon', 8, 'key', true, NULL),
    ('astra', 'openai', 'gpt-6.3-astra', 'GPT Astra', 10, 'subscription,key', true, NULL),
    ('opus', 'anthropic', 'claude-opus-5-6', 'Claude Opus', 10, 'subscription,key', true, NULL),
    ('carbon', 'google', 'gemini-4-carbon', 'Gemini Carbon', 10, 'key', true, NULL),
    ('deepseek', 'deepseek', 'deepseek-flash', 'DeepSeek Flash', 6, 'key', false, 4),
    ('mistral', 'mistral', 'mistral-5-flash', 'Mistral 5 Flash', 6, 'key', false, 5);

-- How many AIs a league is to have and how hard they think there.
CREATE TABLE central_identity.ai_leagues (
    league smallint PRIMARY KEY CHECK (league BETWEEN 6 AND 10),
    players smallint NOT NULL DEFAULT 4 CHECK (players BETWEEN 0 AND 8),
    effort text NOT NULL CHECK (effort IN ('low', 'medium', 'high')),
    changed_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp(),
    changed_by uuid REFERENCES central_identity.accounts(id) ON DELETE SET NULL
);
REVOKE ALL ON central_identity.ai_leagues FROM PUBLIC;
INSERT INTO central_identity.ai_leagues (league, effort) VALUES
    (6, 'low'), (7, 'low'), (8, 'medium'), (9, 'medium'), (10, 'medium');

-- What a provider may be used for. The runner keeps to it; NULL is no limit,
-- and then the provider's own limit is the only one.
CREATE TABLE central_identity.ai_providers (
    provider text PRIMARY KEY CHECK (provider IN ('anthropic', 'openai', 'google', 'deepseek', 'mistral')),
    subscription_daily smallint CHECK (subscription_daily BETWEEN 1 AND 500),
    subscription_at_once smallint NOT NULL DEFAULT 1 CHECK (subscription_at_once BETWEEN 1 AND 16),
    -- US cents: the whole provider in a UTC month, one AI in a UTC day
    month_cents integer CHECK (month_cents BETWEEN 1 AND 1000000),
    day_cents integer CHECK (day_cents BETWEEN 1 AND 100000),
    changed_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp(),
    changed_by uuid REFERENCES central_identity.accounts(id) ON DELETE SET NULL
);
REVOKE ALL ON central_identity.ai_providers FROM PUBLIC;
INSERT INTO central_identity.ai_providers (provider, subscription_at_once) VALUES
    ('anthropic', 2), ('openai', 1), ('google', 1), ('deepseek', 1), ('mistral', 1);

-- The AIs that hold a place in a league. Such an AI has the rank of its
-- rating from its first game on, and never a numbered place.
CREATE TABLE central_identity.ai_league_players (
    account_id uuid PRIMARY KEY REFERENCES central_identity.ai_players(account_id) ON DELETE CASCADE,
    league smallint NOT NULL REFERENCES central_identity.ai_leagues(league),
    model text NOT NULL REFERENCES central_identity.ai_models(key),
    -- the rating it starts every season with
    start_elo integer NOT NULL CHECK (start_elo BETWEEN 500 AND 2700),
    -- whether it has a name somebody chose; without one it cannot be switched on
    named boolean NOT NULL DEFAULT false,
    joined_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp()
);
CREATE INDEX ai_league_players_league ON central_identity.ai_league_players(league);
REVOKE ALL ON central_identity.ai_league_players FROM PUBLIC;

-- Which model an AI plays with, at what effort, since when. The newest row
-- counts; a new one starts the AI's first games again.
CREATE TABLE central_identity.ai_mind_changes (
    id uuid PRIMARY KEY DEFAULT pg_catalog.uuidv7(),
    account_id uuid NOT NULL REFERENCES central_identity.ai_players(account_id) ON DELETE CASCADE,
    model text NOT NULL CHECK (model ~ '^[a-z0-9_.-]{1,64}$'),
    effort text NOT NULL CHECK (effort IN ('low', 'medium', 'high')),
    changed_by uuid REFERENCES central_identity.accounts(id) ON DELETE SET NULL,
    changed_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp()
);
CREATE INDEX ai_mind_changes_account ON central_identity.ai_mind_changes(account_id, id);
REVOKE ALL ON central_identity.ai_mind_changes FROM PUBLIC;

-- What a runner last said about the ways to its AI's model.
CREATE TABLE central_identity.ai_paths (
    account_id uuid NOT NULL REFERENCES central_identity.ai_league_players(account_id) ON DELETE CASCADE,
    path text NOT NULL CHECK (path IN ('subscription', 'key')),
    state text NOT NULL CHECK (state ~ '^[a-z_]{1,32}$'),
    until timestamptz,
    games_today integer CHECK (games_today >= 0),
    month_cents integer CHECK (month_cents >= 0),
    seen_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp(),
    PRIMARY KEY (account_id, path)
);
REVOKE ALL ON central_identity.ai_paths FROM PUBLIC;

-- Ready decks for a league, dealt to its new AIs as copies of their own.
CREATE TABLE central_identity.ai_league_decks (
    league smallint NOT NULL REFERENCES central_identity.ai_leagues(league),
    format text NOT NULL CHECK (format IN ('standard', 'highlander', 'commander')),
    name text NOT NULL CHECK (pg_catalog.char_length(name) BETWEEN 1 AND 60
        AND name !~ '[[:cntrl:]]' AND name = pg_catalog.btrim(name)),
    cards jsonb NOT NULL CHECK (pg_catalog.jsonb_typeof(cards) = 'array'
        AND pg_catalog.jsonb_array_length(cards) BETWEEN 1 AND 250),
    reserve jsonb NOT NULL DEFAULT '[]' CHECK (pg_catalog.jsonb_typeof(reserve) = 'array'
        AND pg_catalog.jsonb_array_length(reserve) <= 64),
    PRIMARY KEY (league, format, name)
);
REVOKE ALL ON central_identity.ai_league_decks FROM PUBLIC;

-- What the service writes beside an AI's setup, its decks and a match is in
-- tables of its own: a new right on an older table would keep the previous
-- release from starting (docs/operations/migrations.md, "The previous release's role
-- check").

-- The cards a model may exchange into a deck; none leaves it to the rules for
-- colours and sets.
CREATE TABLE central_identity.ai_deck_reserves (
    deck_id uuid PRIMARY KEY REFERENCES central_identity.ai_decks(id) ON DELETE CASCADE,
    cards jsonb NOT NULL CHECK (pg_catalog.jsonb_typeof(cards) = 'array'
        AND pg_catalog.jsonb_array_length(cards) <= 64)
);
REVOKE ALL ON central_identity.ai_deck_reserves FROM PUBLIC;

-- A model's exchanges follow its results, no longer the day: cards after a
-- loss, and after one by which it fell a division or a league. Without a row
-- it exchanges none. `ai_setups.cards_per_day` stays for the release before
-- and is not read any more.
CREATE TABLE central_identity.ai_exchange_rules (
    account_id uuid PRIMARY KEY REFERENCES central_identity.ai_setups(account_id) ON DELETE CASCADE,
    after_loss smallint NOT NULL CHECK (after_loss BETWEEN 0 AND 1),
    after_drop smallint NOT NULL CHECK (after_drop BETWEEN 0 AND 3)
);
REVOKE ALL ON central_identity.ai_exchange_rules FROM PUBLIC;

-- Whether a model is to be asked for names, and those it proposed, each with
-- what Central says about it.
CREATE TABLE central_identity.ai_names (
    account_id uuid PRIMARY KEY REFERENCES central_identity.ai_setups(account_id) ON DELETE CASCADE,
    wanted boolean NOT NULL,
    ideas jsonb NOT NULL DEFAULT '[]' CHECK (pg_catalog.jsonb_typeof(ideas) = 'array'
        AND pg_catalog.jsonb_array_length(ideas) <= 8)
);
REVOKE ALL ON central_identity.ai_names FROM PUBLIC;

-- A version by which a model only took out cards that are not allowed any
-- more: it counts against no exchange.
ALTER TABLE central_identity.ai_deck_versions ADD COLUMN repair boolean NOT NULL DEFAULT false;

-- Another model finished the match in the AI's seat, from this turn on.
CREATE TABLE central_identity.ai_match_substitutes (
    match_id uuid NOT NULL REFERENCES central_identity.ai_matches(match_id) ON DELETE CASCADE,
    turn integer NOT NULL CHECK (turn BETWEEN 0 AND 10000),
    model text NOT NULL CHECK (model ~ '^[a-z0-9_.-]{1,64}$'),
    path text NOT NULL CHECK (path IN ('subscription', 'key')),
    since timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp(),
    PRIMARY KEY (match_id, since)
);
REVOKE ALL ON central_identity.ai_match_substitutes FROM PUBLIC;

-- The house took the AI's seat in the middle of the match: from then on it is
-- a game against the house, and counts as one.
CREATE TABLE central_identity.ai_match_houses (
    match_id uuid PRIMARY KEY REFERENCES central_identity.ai_matches(match_id) ON DELETE CASCADE,
    label text NOT NULL CHECK (pg_catalog.char_length(label) BETWEEN 1 AND 40),
    elo integer NOT NULL,
    since timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp()
);
REVOKE ALL ON central_identity.ai_match_houses FROM PUBLIC;

-- A league AI may be set above what others may; the service asks which it is.
ALTER TABLE central_identity.ai_rating_changes DROP CONSTRAINT ai_rating_changes_after_elo_check,
    ADD CONSTRAINT ai_rating_changes_after_elo_check CHECK (after_elo BETWEEN 500 AND 2700);

-- A language model needs no limit a day any more: what its provider allows
-- ends its day, and an administrator may still set one.
ALTER TABLE central_identity.ai_players DROP CONSTRAINT ai_model_capped;

-- Neither does a league AI earn a badge with a deck: the condition the
-- player's trigger has since 000077.
DROP TRIGGER ranked_deck_earned ON central_identity.ranked_deck_ratings;
CREATE TRIGGER ranked_deck_earned AFTER INSERT OR UPDATE OF games, league, division
    ON central_identity.ranked_deck_ratings FOR EACH ROW
    WHEN (pg_catalog.current_setting('central.rating_by_hand', true) IS DISTINCT FROM 'on')
    EXECUTE FUNCTION central_identity.ranked_earned_badge('deck');

-- A fault of the program that AIs noticed: one report for all who saw it,
-- found by what it is about, and a line for each time. The first few lines
-- keep their text.
CREATE TABLE central_identity.ai_faults (
    signature text PRIMARY KEY CHECK (signature ~ '^[0-9a-f]{32}$'),
    report_id uuid NOT NULL REFERENCES central_identity.reports(id) ON DELETE CASCADE
);
CREATE INDEX ai_faults_report ON central_identity.ai_faults(report_id);
REVOKE ALL ON central_identity.ai_faults FROM PUBLIC;
CREATE TABLE central_identity.ai_fault_sightings (
    id uuid PRIMARY KEY DEFAULT pg_catalog.uuidv7(),
    report_id uuid NOT NULL REFERENCES central_identity.reports(id) ON DELETE CASCADE,
    match_id uuid NOT NULL REFERENCES central_identity.ranked_matches(id) ON DELETE CASCADE,
    account_id uuid NOT NULL REFERENCES central_identity.ai_players(account_id) ON DELETE CASCADE,
    turn integer NOT NULL CHECK (turn BETWEEN 0 AND 10000),
    model text NOT NULL CHECK (pg_catalog.char_length(model) BETWEEN 1 AND 64),
    version text NOT NULL CHECK (pg_catalog.char_length(version) BETWEEN 1 AND 64),
    text text CHECK (pg_catalog.char_length(text) BETWEEN 1 AND 20000),
    seen_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp()
);
CREATE INDEX ai_fault_sightings_report ON central_identity.ai_fault_sightings(report_id, id);
CREATE INDEX ai_fault_sightings_account ON central_identity.ai_fault_sightings(account_id, seen_at);
REVOKE ALL ON central_identity.ai_fault_sightings FROM PUBLIC;
