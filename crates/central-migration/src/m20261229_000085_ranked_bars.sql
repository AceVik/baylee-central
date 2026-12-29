-- An account an administrator keeps out of ranked play until a day, with the
-- reason they typed, which that player is shown (docs/administration.md
-- §"From the game client (25 December 2026)"). At most one an account: the latest
-- stands. It goes when it is lifted, with the account, and by the operator's sweep
-- once it is over.
CREATE TABLE central_identity.ranked_bars (
    account_id uuid PRIMARY KEY REFERENCES central_identity.accounts(id) ON DELETE CASCADE,
    set_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp(),
    until timestamptz NOT NULL,
    reason text NOT NULL CHECK (char_length(reason) BETWEEN 1 AND 200),
    CHECK (until > set_at AND until <= set_at + interval '367 days')
);
REVOKE ALL ON central_identity.ranked_bars FROM PUBLIC;

-- A deleted person leaves the audit (docs/administration.md §"Rules"): the act, its
-- time and who did it stay, the id of whom it was done to goes, and with a changed tag
-- the numbers, by which others knew the account. It is a trigger so that no way of
-- deleting an account can forget it, and it runs as its owner, so that whoever deletes
-- needs no right to change the audit. An AI player is no person: its rows keep the id.
-- BEFORE, because its row in ai_players goes with the account.
CREATE FUNCTION central_identity.leave_audit() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog AS $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM central_identity.ai_players p WHERE p.account_id = OLD.id) THEN
        UPDATE central_identity.audit_events SET account_id = NULL,
            detail = CASE WHEN action = 'account.tag_changed' THEN NULL ELSE detail END
        WHERE account_id = OLD.id;
    END IF;
    RETURN OLD;
END
$$;
REVOKE ALL ON FUNCTION central_identity.leave_audit() FROM PUBLIC;
CREATE TRIGGER leave_audit BEFORE DELETE ON central_identity.accounts
FOR EACH ROW EXECUTE FUNCTION central_identity.leave_audit();

-- Once, for whoever was deleted before the trigger stood. An AI player that was removed
-- is known by its acts alone now.
UPDATE central_identity.audit_events e SET account_id = NULL,
    detail = CASE WHEN e.action = 'account.tag_changed' THEN NULL ELSE e.detail END
WHERE e.account_id IS NOT NULL AND e.action NOT LIKE 'ai.%'
    AND NOT EXISTS (SELECT 1 FROM central_identity.accounts a WHERE a.id = e.account_id);
