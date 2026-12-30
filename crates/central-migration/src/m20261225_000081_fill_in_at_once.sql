-- An AI may fill a search at once (owner, 25.12.2026; docs/play/ai-matches.md
-- section 3): fill_in_after 0 seats one in the very request that begins the
-- search, when nobody can be paired with it. The CHECK that 000053 wrote allows
-- it, a new row starts with it, and a row that still holds the old default
-- follows; a wait an administrator chose otherwise stays. No grant changes.
--
-- The service before this migration reads and applies 0 as this one does, but
-- refuses to write settings that hold it (docs/operations/migrations.md, "An AI at once
-- (migration 000081)").
ALTER TABLE central_identity.ai_settings
    DROP CONSTRAINT ai_settings_fill_in_after_check,
    ADD CONSTRAINT ai_settings_fill_in_after_check CHECK (fill_in_after BETWEEN 0 AND 600),
    ALTER COLUMN fill_in_after SET DEFAULT 0;
UPDATE central_identity.ai_settings SET fill_in_after = 0 WHERE fill_in_after = 60;
