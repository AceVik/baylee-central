-- Local model servers for the assistant (owner, 4.12.2026; docs/assistant.md
-- §8): a base URL is `https://` to a public name, or now `http://` to a
-- server on Central's own machine or a network it reaches privately (LM
-- Studio, llama.cpp, a host across a VPN), with a port. The service holds the
-- URL's shape and where it resolves; this CHECK, as before, only its scheme
-- and length. Nothing else changes: no row, so the saved settings and the
-- sealed key stay as they are, and no grant.
ALTER TABLE central_identity.assistant_settings
    DROP CONSTRAINT assistant_settings_base_url_check,
    ADD CONSTRAINT assistant_settings_base_url_check CHECK (
        (base_url LIKE 'https://%' OR base_url LIKE 'http://%')
        AND char_length(base_url) BETWEEN 12 AND 200);
