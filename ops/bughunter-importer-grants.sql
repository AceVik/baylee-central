-- Optional, offline-only provisioning. The DBA grants central_bughunter_importer
-- to a dedicated login, never to the service, report bridge or regular importers.
BEGIN;
GRANT USAGE ON SCHEMA central_identity TO central_bughunter_importer;
GRANT EXECUTE ON FUNCTION central_identity.stage_bughunter_legacy(uuid,bigint)
    TO central_bughunter_importer;
GRANT INSERT (digest,kind,tier,title_de,title_en,size,width,height,mime,content,source,
              hevc_digest,hevc_size,hevc_content),
    SELECT (id,digest,kind,tier,title_de,title_en,size,width,height,mime,source,
            hevc_digest,hevc_size)
    ON central_identity.advent_art TO central_bughunter_importer;
GRANT SELECT (art_id,framing), INSERT (art_id,framing)
    ON central_identity.playmat_framing TO central_bughunter_importer;
GRANT SELECT (kind,art_id), INSERT (kind,art_id)
    ON central_identity.bughunter_catalog TO central_bughunter_importer;
COMMIT;
