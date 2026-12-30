-- The assistant's settings (owner, 2.12.2026; docs/website/assistant-settings.md §8): one row
-- an administrator edits on the website. Off by default, so nothing is
-- offered until a key is set and the assistant is switched on. The key is
-- kept sealed (central-crypto's `sealed`, bound to `key_host`), never in
-- the clear; the row says which host it was entered for and when. Every
-- save raises `revision`, which the running service compares to decide
-- whether what it holds is older. No existing row, column or grant changes.
CREATE TABLE central_identity.assistant_settings (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    enabled boolean NOT NULL DEFAULT false,
    api text NOT NULL DEFAULT 'deep_seek'
        CHECK (api IN ('deep_seek', 'gemini', 'open_ai', 'compatible')),
    base_url text NOT NULL DEFAULT 'https://api.deepseek.com/v1'
        CHECK (base_url LIKE 'https://%' AND char_length(base_url) BETWEEN 12 AND 200),
    model text NOT NULL DEFAULT 'deepseek-flash'
        CHECK (char_length(model) BETWEEN 1 AND 100),
    provider text NOT NULL DEFAULT 'DeepSeek'
        CHECK (char_length(provider) BETWEEN 1 AND 40),
    low_offered boolean NOT NULL DEFAULT true,
    low_effort text DEFAULT 'low' CHECK (low_effort IN ('low', 'medium', 'high')),
    low_tokens integer NOT NULL DEFAULT 2048 CHECK (low_tokens BETWEEN 256 AND 32768),
    low_secs smallint NOT NULL DEFAULT 20 CHECK (low_secs BETWEEN 5 AND 120),
    medium_offered boolean NOT NULL DEFAULT true,
    medium_effort text DEFAULT 'medium' CHECK (medium_effort IN ('low', 'medium', 'high')),
    medium_tokens integer NOT NULL DEFAULT 4096 CHECK (medium_tokens BETWEEN 256 AND 32768),
    medium_secs smallint NOT NULL DEFAULT 45 CHECK (medium_secs BETWEEN 5 AND 120),
    high_offered boolean NOT NULL DEFAULT true,
    high_effort text DEFAULT 'high' CHECK (high_effort IN ('low', 'medium', 'high')),
    high_tokens integer NOT NULL DEFAULT 8192 CHECK (high_tokens BETWEEN 256 AND 32768),
    high_secs smallint NOT NULL DEFAULT 90 CHECK (high_secs BETWEEN 5 AND 120),
    daily_per_account smallint NOT NULL DEFAULT 30 CHECK (daily_per_account BETWEEN 0 AND 500),
    running smallint NOT NULL DEFAULT 8 CHECK (running BETWEEN 1 AND 32),
    daily_all integer NOT NULL DEFAULT 2000 CHECK (daily_all BETWEEN 0 AND 100000),
    key_sealed bytea CHECK (octet_length(key_sealed) BETWEEN 61 AND 296),
    key_host text CHECK (char_length(key_host) BETWEEN 3 AND 253),
    key_set_at timestamptz,
    revision bigint NOT NULL DEFAULT 0 CHECK (revision >= 0),
    changed_at timestamptz,
    changed_by uuid,
    CONSTRAINT assistant_key_whole CHECK (
        (key_sealed IS NULL) = (key_host IS NULL)
        AND (key_sealed IS NULL) = (key_set_at IS NULL)),
    CONSTRAINT assistant_on_needs_key CHECK (NOT enabled OR key_sealed IS NOT NULL),
    CONSTRAINT assistant_on_needs_tier CHECK (
        NOT enabled OR low_offered OR medium_offered OR high_offered)
);
INSERT INTO central_identity.assistant_settings (singleton) VALUES (true);
REVOKE ALL ON central_identity.assistant_settings FROM PUBLIC;
