-- The carousel's search window (owner, 29.11.2026: AIs are paired under the
-- conditions people are; docs/play/ai-matches.md section 7). An AI that asks the
-- carousel for a match waits as a person's ticket waits, from its first ask
-- that may wait, and the Elo window widens with that wait as the queue's
-- does. One row per AI and format: when that search began and when the AI
-- last asked. Only the AI itself writes its row. A search ends with the
-- first match made for the AI in its format after it began, and lapses when
-- the AI has not asked for a while; both are read, never stored, so no other
-- transaction writes the row. It goes with the AI's account, which the
-- asking transaction already shares, so its key check waits for nothing new.
CREATE TABLE central_identity.ai_searches (
    account_id uuid NOT NULL REFERENCES central_identity.accounts(id) ON DELETE CASCADE,
    format text NOT NULL CHECK (format IN ('standard', 'highlander', 'commander')),
    since timestamptz NOT NULL,
    asked_at timestamptz NOT NULL,
    PRIMARY KEY (account_id, format),
    CONSTRAINT ai_search_order CHECK (since <= asked_at)
);
-- Searches begun lately, which tell a sparse field from a busy one.
CREATE INDEX ai_searches_begun ON central_identity.ai_searches(format, since);
REVOKE ALL ON central_identity.ai_searches FROM PUBLIC;

-- Whether a match was made for an account in a format since a moment, from
-- either seat, without reading every match the account ever played.
CREATE INDEX ranked_matches_account_a_made
    ON central_identity.ranked_matches(account_a, format, created_at);
CREATE INDEX ranked_matches_account_b_made
    ON central_identity.ranked_matches(account_b, format, created_at);
