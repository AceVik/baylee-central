-- An alternate is a separate, complete WebP on the same immutable art row.
-- No new entitlement or lookup by digest. Nullable columns leave the original
-- payload and its identity intact and avoid rewriting existing TOAST data.
ALTER TABLE central_identity.advent_art
    ADD COLUMN hevc_content bytea,
    ADD COLUMN hevc_size integer,
    ADD COLUMN hevc_digest bytea,
    ADD CONSTRAINT advent_art_hevc_check CHECK (
        (hevc_content IS NULL AND hevc_size IS NULL AND hevc_digest IS NULL)
        OR (
            kind IN ('sleeve','playmat')
            AND hevc_content IS NOT NULL AND hevc_size IS NOT NULL AND hevc_digest IS NOT NULL
            AND hevc_size BETWEEN 1 AND 16777216 AND octet_length(hevc_content)=hevc_size
            AND hevc_digest=sha256(hevc_content) AND hevc_digest<>digest
        )
    );
-- Mirror the default representation: fetch only the requested byte range.
ALTER TABLE central_identity.advent_art ALTER COLUMN hevc_content SET STORAGE EXTERNAL;
