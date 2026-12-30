-- Wider limits for the assistant (owner, 4.12.2026; docs/website/assistant-settings.md §5):
-- a tier may write up to 131072 tokens and take up to 1024 seconds (a large
-- model's whole answer, a slow local server), an account may ask 16384
-- times a UTC day, 128 requests may run at once and 1048576 a UTC day for
-- everyone. The service holds each number to its range; these CHECKs repeat
-- the ranges and nothing else. No row, column, default or grant changes, so
-- the saved settings and the sealed key stay as they are.
ALTER TABLE central_identity.assistant_settings
    DROP CONSTRAINT assistant_settings_low_tokens_check,
    DROP CONSTRAINT assistant_settings_low_secs_check,
    DROP CONSTRAINT assistant_settings_medium_tokens_check,
    DROP CONSTRAINT assistant_settings_medium_secs_check,
    DROP CONSTRAINT assistant_settings_high_tokens_check,
    DROP CONSTRAINT assistant_settings_high_secs_check,
    DROP CONSTRAINT assistant_settings_daily_per_account_check,
    DROP CONSTRAINT assistant_settings_running_check,
    DROP CONSTRAINT assistant_settings_daily_all_check,
    ADD CONSTRAINT assistant_settings_low_tokens_check CHECK (low_tokens BETWEEN 256 AND 131072),
    ADD CONSTRAINT assistant_settings_low_secs_check CHECK (low_secs BETWEEN 5 AND 1024),
    ADD CONSTRAINT assistant_settings_medium_tokens_check CHECK (medium_tokens BETWEEN 256 AND 131072),
    ADD CONSTRAINT assistant_settings_medium_secs_check CHECK (medium_secs BETWEEN 5 AND 1024),
    ADD CONSTRAINT assistant_settings_high_tokens_check CHECK (high_tokens BETWEEN 256 AND 131072),
    ADD CONSTRAINT assistant_settings_high_secs_check CHECK (high_secs BETWEEN 5 AND 1024),
    ADD CONSTRAINT assistant_settings_daily_per_account_check CHECK (daily_per_account BETWEEN 0 AND 16384),
    ADD CONSTRAINT assistant_settings_running_check CHECK (running BETWEEN 1 AND 128),
    ADD CONSTRAINT assistant_settings_daily_all_check CHECK (daily_all BETWEEN 0 AND 1048576);
