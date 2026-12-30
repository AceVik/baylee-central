-- A rating an administrator sets by hand, only ever for an AI player
-- (docs/play/ai-setup.md section 12): what it was, what it became and who.
CREATE TABLE central_identity.ai_rating_changes (
    id uuid PRIMARY KEY DEFAULT pg_catalog.uuidv7(),
    account_id uuid NOT NULL REFERENCES central_identity.ai_players(account_id) ON DELETE CASCADE,
    season_id uuid NOT NULL REFERENCES central_identity.ranked_seasons(id),
    format text NOT NULL CHECK (format IN ('standard', 'highlander', 'commander')),
    -- NULL: it had no rating in this format
    before_elo integer,
    after_elo integer NOT NULL CHECK (after_elo BETWEEN 500 AND 2239),
    -- confirmed games at that moment
    games integer NOT NULL CHECK (games >= 0),
    -- whether it is the rating the AI was made with
    at_start boolean NOT NULL DEFAULT false,
    -- the administrator, kept as in 000076; NULL also for the operator
    changed_by uuid REFERENCES central_identity.accounts(id) ON DELETE SET NULL,
    changed_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp()
);
CREATE INDEX ai_rating_changes_account ON central_identity.ai_rating_changes(account_id, format, id);
REVOKE ALL ON central_identity.ai_rating_changes FROM PUBLIC;

-- A badge, and the cosmetics that follow it, are earned in matches: a rating
-- set by hand passes the trigger by. The function stays as it is.
DROP TRIGGER ranked_player_earned ON central_identity.ranked_ratings;
CREATE TRIGGER ranked_player_earned AFTER INSERT OR UPDATE OF games, league, division
    ON central_identity.ranked_ratings FOR EACH ROW
    WHEN (pg_catalog.current_setting('central.rating_by_hand', true) IS DISTINCT FROM 'on')
    EXECUTE FUNCTION central_identity.ranked_earned_badge('player');
