-- Anthropic's Messages API as a kind of API for the assistant (owner,
-- 4.12.2026; docs/website/assistant-settings.md §2, §8): the `api` column's CHECK takes
-- 'anthropic' beside the four kinds it held. Nothing else changes: no row,
-- so the saved settings stay as they are, and no grant.
ALTER TABLE central_identity.assistant_settings
    DROP CONSTRAINT assistant_settings_api_check,
    ADD CONSTRAINT assistant_settings_api_check
        CHECK (api IN ('deep_seek', 'gemini', 'open_ai', 'anthropic', 'compatible'));
