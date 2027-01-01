-- Optional answers and observations have the lifetime of the account.
CREATE TABLE central_identity.account_about (
    account_id uuid PRIMARY KEY REFERENCES central_identity.accounts(id) ON DELETE CASCADE,
    registered_by text CHECK (registered_by = 'website'),
    country text CHECK (country ~ '^[A-Z]{2}$'),
    last_country text CHECK (last_country ~ '^[A-Z]{2}$'),
    page_language text CHECK (page_language ~ '^[a-zA-Z-]{2,16}$'),
    browser_language text CHECK (browser_language ~ '^[a-zA-Z0-9-]{1,16}$'),
    referring_host text CHECK (length(referring_host) <= 253 AND referring_host ~ '^[a-z0-9.-]+$'),
    campaign text CHECK (campaign ~ '^[a-z0-9-]{1,32}$'),
    source text CHECK (source IN ('youtube','twitch','search','reddit','discord','tiktok',
        'instagram','x','friend','forum','news','github','event','other')),
    words text CHECK (length(words) BETWEEN 1 AND 120 AND words = btrim(words)
        AND words !~ '[[:cntrl:]]'),
    birth date CHECK (birth >= DATE '1900-01-01' AND
        birth <= (CURRENT_TIMESTAMP AT TIME ZONE 'UTC')::date - interval '13 years'),
    signed_in_by text CHECK (signed_in_by IN ('website','play','client')),
    first_sign_in timestamptz,
    client_language text CHECK (client_language ~ '^[a-zA-Z0-9-]{1,16}$'),
    system text CHECK (system IN ('linux','windows','macos','ios','android','other')),
    machine text CHECK (machine IN ('desktop','phone','tablet','console','other')),
    version text CHECK (version ~ '^[0-9][a-zA-Z0-9.+-]{0,31}$')
);
CREATE TABLE central_identity.account_days (
    account_id uuid REFERENCES central_identity.accounts(id) ON DELETE CASCADE,
    day date NOT NULL,
    PRIMARY KEY (account_id, day)
);
CREATE INDEX account_days_day ON central_identity.account_days(day);
REVOKE ALL ON central_identity.account_about, central_identity.account_days FROM PUBLIC;
