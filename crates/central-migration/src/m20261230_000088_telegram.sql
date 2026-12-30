-- All references to the role and to another person's account cascade.
-- No message body, report text, name, token or plaintext code is stored here.
CREATE TABLE central_identity.telegram_state (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    bot bigint CHECK (bot > 0),
    username text CHECK (username ~ '^[A-Za-z0-9_]{5,32}$'),
    -- When this bot was set up. Whoever registered before is no new player.
    since timestamptz NOT NULL DEFAULT 'infinity',
    -- The newest version seen of each. An older one is never announced.
    central_version text,
    gateway_version text,
    client_version text,
    pause_until timestamptz NOT NULL DEFAULT '-infinity'
);
INSERT INTO central_identity.telegram_state DEFAULT VALUES;
CREATE TABLE central_identity.telegram_codes (
    account_id uuid NOT NULL,
    role text NOT NULL DEFAULT 'admin' CHECK (role='admin'),
    channel boolean NOT NULL,
    german boolean NOT NULL,
    digest bytea UNIQUE NOT NULL CHECK (octet_length(digest)=32),
    expires timestamptz NOT NULL DEFAULT (clock_timestamp()+interval '10 minutes'),
    PRIMARY KEY (account_id,channel),
    FOREIGN KEY (account_id,role) REFERENCES central_identity.account_roles ON DELETE CASCADE
);
CREATE TABLE central_identity.telegram_targets (
    id uuid PRIMARY KEY DEFAULT pg_catalog.uuidv7() CHECK (pg_catalog.uuid_extract_version(id) IS NOT DISTINCT FROM 7),
    account_id uuid NOT NULL,
    role text NOT NULL DEFAULT 'admin' CHECK (role='admin'),
    channel boolean NOT NULL,
    chat bigint NOT NULL UNIQUE CHECK ((chat < 0)=channel AND chat<>0 AND chat BETWEEN -4503599627370495 AND 4503599627370495),
    german boolean NOT NULL,
    -- NULL follows the presence of a channel until an explicit choice.
    switches integer CHECK (switches BETWEEN 0 AND 511),
    next_send timestamptz NOT NULL DEFAULT '-infinity',
    UNIQUE(account_id,channel),
    FOREIGN KEY (account_id,role) REFERENCES central_identity.account_roles ON DELETE CASCADE
);
CREATE TABLE central_identity.telegram_first (
    account_id uuid PRIMARY KEY REFERENCES central_identity.accounts ON DELETE CASCADE
);
CREATE TABLE central_identity.telegram_jobs (
    id uuid PRIMARY KEY DEFAULT pg_catalog.uuidv7() CHECK (pg_catalog.uuid_extract_version(id) IS NOT DISTINCT FROM 7),
    target uuid NOT NULL REFERENCES central_identity.telegram_targets ON DELETE CASCADE,
    event integer NOT NULL CHECK (event IN (1,2,4,8,16,32,64,128,256)),
    peer uuid REFERENCES central_identity.accounts ON DELETE CASCADE,
    message_id uuid REFERENCES central_identity.chat_messages ON DELETE CASCADE,
    gateway uuid REFERENCES central_identity.gateways ON DELETE CASCADE,
    label text CHECK (length(label)<=32),
    version text CHECK (length(version)<=128),
    signature text CHECK (length(signature)<=256),
    amount bigint NOT NULL DEFAULT 1 CHECK (amount>0),
    due timestamptz NOT NULL DEFAULT clock_timestamp(),
    created timestamptz NOT NULL DEFAULT clock_timestamp(),
    attempts integer NOT NULL DEFAULT 0 CHECK (attempts BETWEEN 0 AND 10),
    lease uuid,
    CHECK ((event=1)=(message_id IS NOT NULL)),
    CHECK ((event IN (1,2))=(peer IS NOT NULL))
);
CREATE INDEX telegram_due ON central_identity.telegram_jobs(due,target);
CREATE INDEX telegram_target_jobs ON central_identity.telegram_jobs(target,due);
CREATE INDEX telegram_peers ON central_identity.telegram_jobs(peer) WHERE peer IS NOT NULL;
CREATE INDEX telegram_messages ON central_identity.telegram_jobs(message_id) WHERE message_id IS NOT NULL;
-- Its row stays after the notice, so that a person is announced once per unread
-- conversation and once a day for a contact request, however often they ask.
CREATE UNIQUE INDEX telegram_conversation ON central_identity.telegram_jobs(target,peer) WHERE event=1;
CREATE UNIQUE INDEX telegram_request ON central_identity.telegram_jobs(target,peer) WHERE event=2;
CREATE INDEX telegram_crashes ON central_identity.telegram_jobs(target,signature,created) WHERE event=8;

-- A private chat receives the global events in the absence of a channel.
CREATE VIEW central_identity.telegram_enabled WITH (security_invoker=true) AS
SELECT t.*, coalesce(t.switches, CASE WHEN t.channel THEN 508
    WHEN EXISTS (SELECT FROM central_identity.telegram_targets c WHERE c.account_id=t.account_id AND c.channel)
    THEN 3 ELSE 511 END) AS mask
FROM central_identity.telegram_targets t
WHERE EXISTS (SELECT FROM central_identity.telegram_state WHERE bot IS NOT NULL);

-- These triggers need no right from the previous release. Their inputs are
-- rows already admitted by the same transaction. No arbitrary SQL or caller
-- supplied role, destination, delivery time or description.
CREATE FUNCTION central_identity.telegram_event() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog AS $$
DECLARE
    person uuid;
    host uuid;
    recipient uuid;
    author uuid;
    category integer;
BEGIN
    IF NOT EXISTS (SELECT FROM central_identity.telegram_state WHERE bot IS NOT NULL) THEN
        RETURN NEW;
    END IF;
    CASE TG_TABLE_NAME
    WHEN 'accounts' THEN
        category := 128;
        IF EXISTS (SELECT FROM central_identity.ai_players WHERE account_id=NEW.id) THEN RETURN NEW; END IF;
    WHEN 'social_contacts' THEN
        category := 2;
        author := NEW.requested_by;
        recipient := CASE WHEN NEW.low=author THEN NEW.high ELSE NEW.low END;
    WHEN 'play_sessions' THEN
        person := NEW.account_id;
        host := NEW.gateway_id;
    WHEN 'gateway_sids' THEN
        SELECT account_id INTO person FROM central_identity.sessions WHERE digest=NEW.session_digest AND runner_token IS NULL;
        IF person IS NULL THEN RETURN NEW; END IF;
        SELECT id INTO host FROM central_identity.gateways WHERE origin=NEW.stream AND deleted_at IS NULL;
    ELSE
        RAISE EXCEPTION 'unexpected notification source';
    END CASE;
    IF person IS NOT NULL THEN
        IF NOT EXISTS (SELECT FROM central_identity.accounts a JOIN central_identity.telegram_state s ON a.created_at>=s.since
                WHERE a.id=person AND a.source='registered')
            OR EXISTS (SELECT FROM central_identity.ai_players WHERE account_id=person) THEN RETURN NEW; END IF;
        INSERT INTO central_identity.telegram_first VALUES (person) ON CONFLICT DO NOTHING;
        IF NOT FOUND THEN RETURN NEW; END IF;
        category := 256;
    END IF;
    INSERT INTO central_identity.telegram_jobs(target,event,peer,gateway)
        SELECT id,category,author,host FROM central_identity.telegram_enabled
        WHERE (recipient IS NULL OR account_id=recipient) AND mask & category <> 0
        ON CONFLICT DO NOTHING;
    RETURN NEW;
END $$;
CREATE TRIGGER telegram_registration AFTER UPDATE OF credential ON central_identity.accounts
    FOR EACH ROW WHEN (OLD.credential IS NULL AND NEW.credential IS NOT NULL AND NEW.source='registered')
    EXECUTE FUNCTION central_identity.telegram_event();
CREATE TRIGGER telegram_request AFTER INSERT ON central_identity.social_contacts
    FOR EACH ROW WHEN (NOT NEW.accepted) EXECUTE FUNCTION central_identity.telegram_event();
CREATE TRIGGER telegram_browser AFTER INSERT ON central_identity.play_sessions
    FOR EACH ROW EXECUTE FUNCTION central_identity.telegram_event();
CREATE TRIGGER telegram_native AFTER INSERT ON central_identity.gateway_sids
    FOR EACH ROW WHEN (NOT NEW.ai_seat AND NEW.purpose IN ('admit','ranked')) EXECUTE FUNCTION central_identity.telegram_event();
REVOKE ALL ON FUNCTION central_identity.telegram_event() FROM PUBLIC;
REVOKE ALL ON central_identity.telegram_state, central_identity.telegram_codes, central_identity.telegram_first,
    central_identity.telegram_targets, central_identity.telegram_jobs, central_identity.telegram_enabled FROM PUBLIC;
