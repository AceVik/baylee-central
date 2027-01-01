//! Exact runtime privileges: rewriting archives remains operator-only. The
//! runtime opens and closes registration and keeps its one row. It grants and removes
//! administrator roles, appends to the audit, which it cannot rewrite or
//! delete, and approves, enables and disables gateways as an administrator
//! decides (`docs/administration.md`), never deleting an approval. It stores
//! gateway tokens and may set only when one was revoked or last used. It adds
//! and ages out each gateway's revocations and never rewrites one. It adds and
//! deletes the codes of a browser's sign-in at a gateway, and renews and ends
//! the play sessions that come of them. It adds, seals once and deletes the
//! codes of the page's sign-in, adds and deletes the tickets of its sockets, and
//! notes which ranked tickets the page has. It adds and deletes the devices that sign in
//! with a key of their own and may set only when one last did. It
//! files reports and their parts once, triages a report by column and
//! deletes reports; it never changes a report's words, a part or its history.
//! It stores report tokens with the rights they keep, and may set only when
//! one was revoked, by whom, and last used.
//! It replaces and deletes profile pictures, files picture reports and
//! decides them by column, but never deletes one (the operator's sweep does).
//! It adds a donation once and converts one that came without a rate, by its
//! euro column alone; it reads the donations' sums and never writes them.
//! It reads the activity counts the sweep keeps and never writes them.
//! It adds a live match's deck title once per seat and never changes or
//! removes one; the match's end does (migration 000071's trigger).
//! It adds one to a month's country count, never changes another column
//! and deletes none.
//! It creates, changes and switches AI players, deletes one only with its
//! account, never changes one's kind or profile, keeps a runner's offers and
//! an AI's carousel search, which it never deletes, and
//! writes a person's AI consent and how a match with an AI was made once
//! (`docs/play/ai-players.md`). It stores AI runner tokens with the accounts they
//! list and never deletes one, may set only when one was revoked, by whom,
//! and last used, and adds and prunes the record of each exchange.
use super::{AccountStore, statement};
use sea_orm::ConnectionTrait;

const REQUIRED_GRANTS: &str = "WITH required(name, privileges, updatable) AS (VALUES
             ('accounts', ARRAY['SELECT','INSERT','UPDATE','DELETE'], NULL::text[]),
             ('sessions', ARRAY['SELECT','INSERT','UPDATE','DELETE'], NULL),
             ('private_objects', ARRAY['SELECT','INSERT','UPDATE','DELETE'], NULL),
             ('gateways', ARRAY['SELECT','INSERT','UPDATE'], NULL),
             ('gateway_admins', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('gateway_streams', ARRAY['SELECT','INSERT','UPDATE'], NULL),
             ('gateway_sids', ARRAY['SELECT','INSERT','DELETE'], ARRAY['ranked_proof_until']),
             ('gateway_revocations', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('gateway_approvals', ARRAY['SELECT'], ARRAY['enabled','ranked_verified']),
             ('gateway_tokens', ARRAY['SELECT','INSERT'], ARRAY['revoked_at','last_used_at']),
             ('migration_archives', ARRAY['SELECT','INSERT'], NULL),
             ('gateway_terms', ARRAY['SELECT','INSERT'], NULL),
             ('gateway_terms_texts', ARRAY['SELECT','INSERT'], NULL),
             ('terms_acceptances', ARRAY['SELECT','INSERT'], NULL),
             ('registration', ARRAY['SELECT'], ARRAY['open','changed_at','changed_by']),
             ('deck_cover_lists', ARRAY['SELECT','INSERT'], ARRAY['revision']),
             ('deck_covers', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('telegram_state', ARRAY['SELECT','UPDATE'], NULL),
             ('telegram_codes', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('telegram_targets', ARRAY['SELECT','INSERT','DELETE'], ARRAY['german','switches','next_send']),
             ('telegram_jobs', ARRAY['SELECT','INSERT','DELETE'], ARRAY['message_id','amount','due','attempts','lease']),
             ('telegram_first', ARRAY[]::text[], NULL),
             ('telegram_enabled', ARRAY['SELECT'], NULL),
             ('account_roles', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('account_emails', ARRAY['SELECT','INSERT','UPDATE','DELETE'], NULL),
             ('account_email_pending', ARRAY['SELECT','INSERT','UPDATE','DELETE'], NULL),
             ('audit_events', ARRAY['SELECT','INSERT'], NULL),
             ('pairings', ARRAY['SELECT','INSERT','UPDATE','DELETE'], NULL),
             ('page_codes', ARRAY['SELECT','INSERT','DELETE'], ARRAY['sealed','session_digest']),
             ('socket_tickets', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('ranked_page_tickets', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('sign_in_devices', ARRAY['SELECT','INSERT','DELETE'], ARRAY['last_used_at']),
             ('play_codes', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('play_sessions', ARRAY['SELECT','INSERT','DELETE'], ARRAY['expires_at','website_session']),
             ('social_contacts', ARRAY['SELECT','INSERT','UPDATE','DELETE'], NULL),
             ('social_blocks', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('social_budgets', ARRAY['SELECT','INSERT','UPDATE'], NULL),
             ('friend_invites', ARRAY['SELECT','INSERT'], ARRAY['pending_account_id','pending_until','redeemed_by','redeemed_at','revoked_at']),
             ('bughunter_totals', ARRAY['SELECT'], NULL),
             ('bughunter_receipts', ARRAY[]::text[], NULL),
             ('bughunter_legacy', ARRAY[]::text[], NULL),
             ('bughunter_catalog', ARRAY[]::text[], NULL),
             ('bughunter_available', ARRAY['SELECT'], NULL),
             ('media_starts', ARRAY['SELECT','INSERT','DELETE'], ARRAY['active']),
             ('chat_media', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('media_space', ARRAY['SELECT'], NULL),
             ('media_report_starts', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('media_report_days', ARRAY['SELECT','INSERT','DELETE'], ARRAY['bytes']),
             ('media_reported', ARRAY['INSERT'], NULL),
             ('media_desk', ARRAY['SELECT'], NULL),
             ('media_unlink', ARRAY['SELECT','DELETE'], NULL),
             ('media_days', ARRAY['SELECT','INSERT','DELETE'], ARRAY['uploads','refusals']),
             ('media_reports', ARRAY['SELECT','INSERT'], ARRAY['submitter','evidence','bytes','sha256']),
             ('chat_devices', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('chat_messages', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('chat_deliveries', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('chat_groups', ARRAY['SELECT','INSERT','UPDATE','DELETE'], NULL),
             ('chat_members', ARRAY['SELECT','INSERT','UPDATE','DELETE'], NULL),
             ('chat_group_pictures', ARRAY['SELECT','INSERT','DELETE'], ARRAY['key','avif','png','sequence','sha256','side','set_at']),
             ('card_printings', ARRAY['SELECT'], NULL),
             ('card_search_names', ARRAY['SELECT'], NULL),
             ('notification_preferences', ARRAY['SELECT','INSERT','UPDATE','DELETE'], NULL),
             ('push_subscriptions', ARRAY['SELECT','INSERT','UPDATE','DELETE'], NULL),
             ('push_jobs', ARRAY['SELECT','INSERT','UPDATE','DELETE'], NULL),
             ('push_releases', ARRAY['SELECT','INSERT'], NULL),
             ('reports', ARRAY['SELECT','INSERT','DELETE'], ARRAY['status','issue_number','assignee','priority','labels','duplicate_of','revision','done_at','deleted_at','updated_at']),
             ('report_parts', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('report_notes', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('report_audit', ARRAY['SELECT','INSERT'], NULL),
             ('report_views', ARRAY['SELECT','INSERT','DELETE'], ARRAY['query']),
             ('report_seen', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('report_tokens', ARRAY['SELECT'], ARRAY['revoked_at','revoked_by','last_used_at']),
             ('pictures', ARRAY['SELECT','INSERT','DELETE'], ARRAY['key','avif','png','sequence','sha256','side','set_at']),
             ('picture_reports', ARRAY['SELECT','INSERT'], ARRAY['state','decided_at','decided_by']),
             ('picture_notices', ARRAY['SELECT','INSERT','UPDATE','DELETE'], NULL),
             ('picture_budgets', ARRAY['SELECT','INSERT','UPDATE'], NULL),
             ('challenges', ARRAY['SELECT','INSERT'], ARRAY['withdrawn']),
             ('challenge_participation', ARRAY['SELECT','INSERT','UPDATE','DELETE'], NULL),
             ('challenge_attempts', ARRAY['SELECT','INSERT','UPDATE','DELETE'], NULL),
             ('challenge_completions', ARRAY['SELECT','INSERT','UPDATE','DELETE'], NULL),
             ('tower_seasons', ARRAY['SELECT','INSERT'], ARRAY['published','withdrawn']),
             ('tower_nodes', ARRAY['SELECT','INSERT'], NULL),
             ('tower_participation', ARRAY['SELECT','INSERT','UPDATE','DELETE'], NULL),
             ('tower_runs', ARRAY['SELECT','INSERT','UPDATE','DELETE'], NULL),
             ('tower_actions', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('tower_scores', ARRAY['SELECT','INSERT','UPDATE','DELETE'], NULL),
             ('tower_accomplishments', ARRAY['SELECT','INSERT','UPDATE','DELETE'], NULL),
             ('tower_access', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('mcp_account_grants', ARRAY['SELECT','INSERT','UPDATE','DELETE'], NULL),
             ('tower_award_issuers', ARRAY['SELECT'], ARRAY['last_used_at']),
             ('tower_award_runs', ARRAY['SELECT','INSERT','UPDATE'], NULL),
             ('tower_award_progress', ARRAY['SELECT','INSERT','UPDATE'], NULL),
             ('tower_award_receipts', ARRAY['SELECT','INSERT'], NULL),
             ('donations', ARRAY['SELECT','INSERT'], ARRAY['euro_cents']),
             ('donation_sums', ARRAY['SELECT'], NULL),
             ('donation_count', ARRAY['SELECT'], NULL),
             ('activity_days', ARRAY['SELECT'], NULL),
             ('activity_weeks', ARRAY['SELECT'], NULL),
             ('chat_days', ARRAY['SELECT','INSERT'], ARRAY['messages']),
             ('ranked_waits', ARRAY['SELECT','INSERT'], NULL),
             ('ranked_pause', ARRAY['SELECT'], NULL),
             ('ranked_bars', ARRAY['SELECT','INSERT','DELETE'], ARRAY['set_at','until','reason']),
             ('ranked_alone', ARRAY['SELECT'], ARRAY['until_position']),
             ('ranked_stops', ARRAY['SELECT'], NULL),
             ('account_days', ARRAY['SELECT','INSERT'], NULL),
             ('account_about', ARRAY['SELECT','INSERT'], ARRAY['last_country','source','words','birth','signed_in_by','first_sign_in','client_language','system','machine','version']),
             ('country_counts', ARRAY['SELECT'], ARRAY['count']),
             ('legacy_deck_transfers', ARRAY['SELECT','DELETE'], ARRAY['next_page']),
             ('ranked_host_aliases', ARRAY['SELECT'], NULL),
             ('ranked_host_permissions', ARRAY['SELECT'], ARRAY['epoch','origin','version','digest','allowed']),
             ('ranked_replicas', ARRAY['SELECT'], ARRAY['seed','generation','standby_id','standby_epoch','primary_until','standby_until','paused_until','phase','position','head_digest','state_digest','opening_chain','setup','initial_pools','initial_evidence','evidence','journal_bytes','retire_at']),
             ('ranked_commands', ARRAY['SELECT','INSERT','DELETE'], ARRAY['evidence']),
             ('ranked_witnesses', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('advent_art',ARRAY['SELECT'],NULL),
             ('playmat_framing',ARRAY['SELECT'],NULL),
             ('advent_campaigns',ARRAY['SELECT'],NULL),
             ('advent_doors',ARRAY['SELECT'],NULL),
             ('advent_solutions',ARRAY['SELECT'],NULL),
             ('advent_entitlements',ARRAY['SELECT'],NULL),
             ('cosmetic_collection',ARRAY['SELECT'],NULL),
             ('cosmetic_equip_rights',ARRAY['SELECT'],NULL),
             ('ranked_cosmetic_catalog',ARRAY['SELECT'],NULL),
             ('ranked_cosmetic_unlocks',ARRAY['SELECT'],NULL),
             ('advent_ranked_looks',ARRAY['SELECT','INSERT','DELETE'],NULL),
             ('advent_table_looks',ARRAY['SELECT','DELETE'],ARRAY['confirmed','expires_at']),
             ('advent_table_outfits',ARRAY['SELECT','DELETE'],NULL),
             ('suspensions', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('announcements', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('heartbeat_history', ARRAY['SELECT'], NULL),
             ('sweep_status', ARRAY['SELECT'], NULL),
             ('ranked_seasons', ARRAY['SELECT'], NULL),
             ('ranked_clocks', ARRAY['SELECT','INSERT','DELETE'], ARRAY['checkpoint']),
             ('ranked_hosts', ARRAY['SELECT'], ARRAY['ranked_epoch','capacity','seen_at','continuity_since','compatibility']),
             ('ranked_matches', ARRAY['SELECT'], ARRAY['claimed_a','claimed_b','game_id','start_fingerprint','deck_a','deck_b','state','outcome','finished_at','lease_until','host_id','ranked_epoch','origin']),
             ('ranked_table_titles', ARRAY['SELECT','INSERT'], NULL),
             ('ranked_tickets', ARRAY['SELECT'], ARRAY['state','match_id']),
             ('ranked_ratings', ARRAY['SELECT','INSERT'], ARRAY['elo','queue_elo','score','placement','allowance','games','wins','losses','draws','league','division','last_at']),
             ('ranked_deck_versions', ARRAY['SELECT','INSERT'], ARRAY['elo','anchor']),
             ('ranked_deck_deductions', ARRAY['SELECT','INSERT'], ARRAY['owed']),
             ('ranked_deck_lines', ARRAY['SELECT','INSERT'], ARRAY['lost']),
             ('ranked_deck_uncounted', ARRAY['SELECT','INSERT'], ARRAY['games']),
             ('ranked_deck_lifts', ARRAY['SELECT'], NULL),
             ('ranked_deck_ratings', ARRAY['SELECT','INSERT'], ARRAY['elo','games','season_games','wins','losses','draws','league','division','last_at']),
             ('ranked_receipts', ARRAY['SELECT','INSERT'], NULL),
             ('ranked_publications', ARRAY['SELECT','INSERT'], ARRAY['published_on','finalized']),
             ('ranked_champions', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('ranked_badge_peaks', ARRAY['SELECT','INSERT'], ARRAY['place']),
             ('ai_players', ARRAY['SELECT','INSERT'], ARRAY['label','enabled','max_games','daily_games','changed_at','changed_by']),
             ('ai_settings', ARRAY['SELECT'], ARRAY['fill_in','fill_in_after','drain_minutes','global_seats','host_reserve','carousel_games','carousel_daily','changed_at','changed_by']),
             ('assistant_settings', ARRAY['SELECT'], ARRAY['enabled','api','base_url','model','provider','low_offered','low_effort','low_tokens','low_secs','medium_offered','medium_effort','medium_tokens','medium_secs','high_offered','high_effort','high_tokens','high_secs','daily_per_account','running','daily_all','key_sealed','key_host','key_set_at','revision','changed_at','changed_by']),
             ('ai_offers', ARRAY['SELECT','INSERT','DELETE'], ARRAY['session_digest','commitment','renewed_at','expires_at']),
             ('ranked_ticket_ai', ARRAY['SELECT','INSERT'], NULL),
             ('ai_matches', ARRAY['SELECT','INSERT'], NULL),
             ('ai_searches', ARRAY['SELECT','INSERT'], ARRAY['since','asked_at']),
             ('ai_setups', ARRAY['SELECT','INSERT'], ARRAY['revision','cards_per_day','colours','card_sets','forbidden','read_revision','read_at','problem','problem_at']),
             ('ai_decks', ARRAY['SELECT','INSERT'], ARRAY['name','version','in_draw','removed_at']),
             ('ai_deck_versions', ARRAY['SELECT','INSERT'], ARRAY['checked_at','commitment','earlier','problems']),
             ('ai_guidance', ARRAY['SELECT','INSERT'], NULL),
             ('ai_rating_changes', ARRAY['SELECT','INSERT'], NULL),
             ('ai_offer_decks', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('ai_minds', ARRAY['SELECT','INSERT','DELETE'], NULL),
             ('ai_templates', ARRAY['SELECT','INSERT','DELETE'], ARRAY['name','cards','seen_at']),
             ('ai_models', ARRAY['SELECT','INSERT','DELETE'], ARRAY['model','label','from_league','paths','plays','substitute','changed_at','changed_by']),
             ('ai_leagues', ARRAY['SELECT'], ARRAY['players','effort','changed_at','changed_by']),
             ('ai_providers', ARRAY['SELECT'], ARRAY['subscription_daily','subscription_at_once','month_cents','day_cents','changed_at','changed_by']),
             ('ai_league_players', ARRAY['SELECT','INSERT','DELETE'], ARRAY['league','model','start_elo','named']),
             ('ai_league_decks', ARRAY['SELECT'], NULL),
             ('ai_mind_changes', ARRAY['SELECT','INSERT'], NULL),
             ('ai_paths', ARRAY['SELECT','INSERT','DELETE'], ARRAY['state','until','games_today','month_cents','seen_at']),
             ('ai_match_substitutes', ARRAY['SELECT','INSERT'], NULL),
             ('ai_match_houses', ARRAY['SELECT','INSERT'], NULL),
             ('ai_deck_reserves', ARRAY['SELECT','INSERT'], ARRAY['cards']),
             ('ai_exchange_rules', ARRAY['SELECT','INSERT','DELETE'], ARRAY['after_loss','after_drop']),
             ('ai_names', ARRAY['SELECT','INSERT'], ARRAY['wanted','ideas']),
             ('ai_faults', ARRAY['SELECT','INSERT'], ARRAY['report_id']),
             ('ai_fault_sightings', ARRAY['SELECT','INSERT'], NULL),
             ('ai_runner_tokens', ARRAY['SELECT'], ARRAY['revoked_at','revoked_by','last_used_at']),
             ('ai_runner_accounts', ARRAY['SELECT','INSERT'], NULL),
             ('ai_runner_signins', ARRAY['SELECT','INSERT','DELETE'], NULL)),
             insert_columns(name,cols) AS (VALUES
               ('advent_table_looks', ARRAY['proof','account_id','gateway_id','sid','game','seat','sleeve','playmat']),
               ('advent_table_outfits', ARRAY['account_id','gateway_id','game','seat','stream','sleeve','playmat']),
               ('ranked_host_aliases', ARRAY['match_id','host_id']),
               ('ranked_host_permissions', ARRAY['match_id','host_id','seat','epoch','origin','version','digest','allowed']),
               ('ranked_replicas', ARRAY['match_id','standby_id','standby_epoch','compatibility']),
               ('ranked_alone', ARRAY['match_id','generation','host_id','from_position']),
               ('ranked_stops', ARRAY['match_id','host_id','generation','position','shared','cause','against_id']),
               ('advent_solutions',ARRAY['account_id','year','door']),
               ('advent_entitlements',ARRAY['account_id','year','door','art_id']),
               ('cosmetic_equip_rights',ARRAY['account_id','art_id','advent_id','league','division','bughunter_id']),
               ('gateway_approvals', ARRAY['gateway_id','enabled']),
               ('report_tokens', ARRAY['name','digest','file','read','triage','purge','created_by','created_at','expires_at']),
               ('ai_runner_tokens', ARRAY['name','digest','created_by','created_at','expires_at']),
               ('ranked_hosts', ARRAY['host_id','ranked_epoch','capacity','seen_at','compatibility']),
               ('ranked_matches', ARRAY['season_id','format','account_a','account_b','commitment_a','commitment_b','host_id','ranked_epoch','origin']),
               ('ranked_tickets', ARRAY['account_id','request_id','season_id','format','commitment','queue_elo','replicable']),
               ('country_counts', ARRAY['month','country','event','count']))
             SELECT pg_catalog.has_function_privilege('central_identity.record_bughunter(uuid,bytea,bytea)', 'EXECUTE')
               AND pg_catalog.has_function_privilege('central_identity.change_season(uuid,uuid,text)', 'EXECUTE')
               AND NOT pg_catalog.has_function_privilege('central_identity.change_season(uuid,uuid,text)', 'EXECUTE WITH GRANT OPTION')
               AND NOT pg_catalog.has_function_privilege('central_identity.count_media()', 'EXECUTE')
               AND NOT pg_catalog.has_function_privilege('central_identity.queue_media_unlink()', 'EXECUTE')
               AND NOT pg_catalog.has_function_privilege('central_identity.remember_beat()', 'EXECUTE')
               AND NOT pg_catalog.has_function_privilege('central_identity.erase_enrolled_legacy()', 'EXECUTE')
               AND NOT pg_catalog.has_function_privilege('central_identity.withdraw_deck_covers()', 'EXECUTE')
               AND NOT pg_catalog.has_function_privilege('central_identity.stage_bughunter_legacy(uuid,bigint)', 'EXECUTE')
               AND NOT pg_catalog.has_function_privilege('central_identity.record_bughunter(uuid,bytea,bytea)', 'EXECUTE WITH GRANT OPTION')
               AND count(*) = (SELECT count(*) FROM required) AND bool_and(
               NOT pg_catalog.pg_has_role(c.relowner, 'USAGE')
               AND NOT EXISTS (SELECT 1 FROM unnest(r.privileges) p WHERE NOT pg_catalog.has_table_privilege(c.oid, p))
               AND ('SELECT' = ANY(r.privileges) OR NOT pg_catalog.has_any_column_privilege(c.oid, 'SELECT'))
               AND NOT pg_catalog.has_table_privilege(c.oid, 'TRUNCATE, REFERENCES, TRIGGER, MAINTAIN, SELECT WITH GRANT OPTION, INSERT WITH GRANT OPTION, UPDATE WITH GRANT OPTION, DELETE WITH GRANT OPTION')
               AND NOT pg_catalog.has_any_column_privilege(c.oid, 'SELECT WITH GRANT OPTION, INSERT WITH GRANT OPTION, UPDATE WITH GRANT OPTION, REFERENCES')
               AND NOT EXISTS (SELECT 1 FROM unnest(ARRAY['INSERT','UPDATE','DELETE']) p
                 WHERE NOT p = ANY(r.privileges) AND pg_catalog.has_table_privilege(c.oid, p))
               AND NOT EXISTS (SELECT 1 FROM unnest(ARRAY['INSERT','UPDATE']) p
                 WHERE NOT p = ANY(r.privileges) AND CASE p WHEN 'INSERT' THEN i.cols IS NULL ELSE r.updatable IS NULL END
                 AND pg_catalog.has_any_column_privilege(c.oid, p))
               AND (i.cols IS NULL OR (
                 (SELECT bool_and(pg_catalog.has_column_privilege(c.oid, u, 'INSERT')) FROM unnest(i.cols) u)
                 AND NOT EXISTS (SELECT 1 FROM pg_catalog.pg_attribute a WHERE a.attrelid = c.oid
                   AND a.attnum > 0 AND NOT a.attisdropped AND NOT a.attname::text = ANY(i.cols)
                   AND pg_catalog.has_column_privilege(c.oid, a.attnum, 'INSERT'))))
               -- A table with updatable columns: UPDATE on exactly those columns.
               AND (r.updatable IS NULL OR (
                 (SELECT bool_and(pg_catalog.has_column_privilege(c.oid, u, 'UPDATE')) FROM unnest(r.updatable) u)
                 AND NOT EXISTS (SELECT 1 FROM pg_catalog.pg_attribute a WHERE a.attrelid = c.oid
                   AND a.attnum > 0 AND NOT a.attisdropped AND NOT a.attname::text = ANY(r.updatable)
                   AND pg_catalog.has_column_privilege(c.oid, a.attnum, 'UPDATE'))))
             ) AS allowed FROM required r LEFT JOIN insert_columns i ON i.name = r.name
             JOIN pg_catalog.pg_class c ON c.relname = r.name
             JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace WHERE n.nspname = 'central_identity'";

impl AccountStore {
    pub(super) async fn valid_grants(&self) -> bool {
        self.db
            .query_one_raw(statement(REQUIRED_GRANTS, vec![]))
            .await
            .ok()
            .flatten()
            .and_then(|row| row.try_get::<bool>("", "allowed").ok())
            == Some(true)
    }
}
