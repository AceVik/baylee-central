-- A nullable retry digest for the official gateway. Existing rows stay
-- unattributed. Not exposed to triage, and distinct from the ledger receipt.
ALTER TABLE central_identity.reports ADD COLUMN bughunter_key bytea
    CHECK (bughunter_key IS NULL OR (octet_length(bughunter_key)=32
        AND kind='bug' AND channel='gateway' AND filed_by='gateway'));
CREATE UNIQUE INDEX bughunter_submission ON central_identity.reports(bughunter_key)
    WHERE bughunter_key IS NOT NULL;

-- Credits survive report expiry but never account deletion. No report IDs,
-- timestamps, reporter pseudonyms or private content belong in this ledger.
CREATE TABLE central_identity.bughunter_receipts (
    receipt bytea PRIMARY KEY CHECK (octet_length(receipt) = 32),
    account_id uuid NOT NULL REFERENCES central_identity.accounts(id) ON DELETE CASCADE
);
CREATE INDEX bughunter_account ON central_identity.bughunter_receipts(account_id);

-- Only aggregate progress is available to the runtime. The view owner reads
-- the underlying receipts, which the HTTP role may neither read nor write.
CREATE VIEW central_identity.bughunter_totals WITH (security_barrier = true) AS
    SELECT account_id, count(*) AS confirmed
    FROM central_identity.bughunter_receipts GROUP BY account_id;
REVOKE ALL ON central_identity.bughunter_receipts, central_identity.bughunter_totals FROM PUBLIC;

-- The DB's report creation time decides eligibility. Midnight in Berlin on
-- 1 January 2027 is 23:00 UTC the previous evening. Neither owner nor time
-- is an argument. An old report cannot be credited by replaying the call.
CREATE FUNCTION central_identity.record_bughunter(p_report uuid, p_sid bytea, p_request bytea)
RETURNS void LANGUAGE sql SECURITY DEFINER SET search_path=pg_catalog AS $$
    INSERT INTO central_identity.bughunter_receipts(receipt,account_id)
    SELECT sha256('bughunter-credit-v1'::bytea || uuid_send(a.id) || p_request), a.id
    FROM central_identity.reports r
    JOIN central_identity.gateways g ON g.id=r.gateway_id AND g.official AND g.deleted_at IS NULL
    JOIN central_identity.gateway_sids k ON k.stream=g.origin AND k.sid=p_sid
    JOIN central_identity.sessions s ON s.digest=k.session_digest AND s.kind='native'
    JOIN central_identity.accounts a ON a.id=s.account_id AND a.credential_revision=s.credential_revision
    LEFT JOIN central_identity.ranked_replicas replica ON replica.match_id=k.ranked_match
    WHERE r.id=p_report AND r.created_at >= TIMESTAMPTZ '2026-12-31 23:00:00+00'
      AND r.bughunter_key=sha256('bughunter-submission-v1'::bytea || uuid_send(a.id) || p_request)
      AND octet_length(p_request)=16 AND a.credential IS NOT NULL AND a.restored
      AND s.expires_at > transaction_timestamp() AND NOT k.ai_seat
      AND (k.purpose='admit' OR (k.purpose='ranked'
          AND k.ranked_generation IS NOT DISTINCT FROM replica.generation
          AND k.ranked_proof_until > transaction_timestamp()))
      AND NOT EXISTS (SELECT 1 FROM central_identity.ai_players p WHERE p.account_id=a.id)
    ON CONFLICT DO NOTHING
$$;
REVOKE ALL ON FUNCTION central_identity.record_bughunter(uuid,bytea,bytea) FROM PUBLIC;
