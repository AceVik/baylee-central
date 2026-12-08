-- One bounded marker on the currently issued access token allows a proven
-- repeated redemption to withdraw that token. Older grants expire normally.
ALTER TABLE central_identity.mcp_account_grants ADD COLUMN redeemed_proof bytea
    CHECK (redeemed_proof IS NULL OR (phase='access' AND octet_length(redeemed_proof)=32));
CREATE UNIQUE INDEX mcp_account_redeemed_proof ON central_identity.mcp_account_grants
    (redeemed_proof) WHERE redeemed_proof IS NOT NULL;
