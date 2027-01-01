//! A live match and its home sessions under the runtime role. Change one
//! fact at a time, keeping even the friendship in place during each block.
use super::super::admin_stats::statement;
use super::{
    AccountStore, DatabaseConnection, Error, HostRequest, ORIGIN, Official, Registered, ServerKeys,
    Token, Uuid, ai, apart, api, enroll, id, login, played::rows_naming, verify,
};
use ai::sql;
use api::{SeatProof, WatchRequest, WatchResponse};
use central_api::wire::{GatewayPurpose, Response};
use central_postgres::RankedHostCredential;
use sea_orm::{ConnectionTrait, TransactionTrait};

const OTHER: &str = "https://watch.example";

struct Home {
    account: Uuid,
    session: Token,
    proof: SeatProof,
}

async fn home(store: &AccountStore, keys: &ServerKeys, name: &str, n: u8) -> Home {
    let identity = enroll(store, keys, name, name).await;
    let session = login(store, keys, identity).await;
    store.confirm_restore(&session, 1).await.unwrap();
    store.close_legacy(name, identity).await.unwrap();
    let mut sid = *b"synthetic visit0";
    sid[15] = n;
    let grant = store
        .gateway_grant(&session, &[ORIGIN], true, GatewayPurpose::Admit, sid)
        .await
        .unwrap();
    Home {
        account: Uuid::from_bytes(identity.account),
        session,
        proof: SeatProof::from_bytes(grant.sid),
    }
}

struct Duel<'a> {
    db: &'a DatabaseConnection,
    store: &'a AccountStore,
    host: Uuid,
    credential: &'a Token,
    player: Home,
    other: Home,
    viewer: Home,
    request: WatchRequest,
}

impl Duel<'_> {
    async fn answer(&self, who: RankedHostCredential<'_>, ask: &WatchRequest, allowed: bool) {
        let answer = self.store.ranked_watch(who, ask).await.unwrap();
        assert_eq!(answer, WatchResponse { allowed });
        let bytes = central_api::encode(&Response::RankedWatch(answer)).unwrap();
        assert_eq!(
            bytes,
            if allowed {
                br#"{"result":"ranked_watch","allowed":true}"#.as_slice()
            } else {
                br#"{"result":"ranked_watch","allowed":false}"#.as_slice()
            }
        );
    }

    async fn check(&self, ask: &WatchRequest, allowed: bool) {
        self.answer(Registered(self.credential), ask, allowed).await;
    }

    async fn visit(&self, allowed: bool) {
        self.check(&self.request, allowed).await;
    }

    async fn offer(&self, player: &Home, allowed: bool) {
        let mut ask = self.request.clone();
        ask.player = player.proof.clone();
        ask.viewer = None;
        self.check(&ask, allowed).await;
    }

    async fn friends(&self, first: &Home, second: &Home, accepted: bool) {
        sql(
            self.db,
            "INSERT INTO central_identity.social_contacts(low,high,requested_by,accepted)
             VALUES (least($1::uuid,$2::uuid),greatest($1,$2),$1,$3)
             ON CONFLICT (low,high) DO UPDATE SET accepted=EXCLUDED.accepted",
            vec![first.account.into(), second.account.into(), accepted.into()],
        )
        .await;
    }

    async fn seats_and_friends(&self) {
        self.offer(&self.player, true).await;
        self.offer(&self.other, true).await;
        self.offer(&self.viewer, false).await;
        self.visit(false).await;
        self.friends(&self.player, &self.viewer, false).await;
        self.visit(false).await;
        self.friends(&self.player, &self.viewer, true).await;
        self.visit(true).await;
        let mut ask = self.request.clone();
        ask.player = self.other.proof.clone();
        self.check(&ask, false).await;
        self.friends(&self.viewer, &self.other, true).await;
        self.check(&ask, true).await;
        self.friends(&self.other, &self.player, true).await;
        for player in [&self.player, &self.other] {
            for viewer in [&self.player, &self.other] {
                ask.player = player.proof.clone();
                ask.viewer = Some(viewer.proof.clone());
                self.check(&ask, false).await;
            }
        }
        sql(
            self.db,
            "DELETE FROM central_identity.social_contacts WHERE requested_by=$1",
            vec![self.player.account.into()],
        )
        .await;
        self.visit(false).await;
        self.offer(&self.player, true).await;
        self.friends(&self.viewer, &self.player, true).await;
        self.visit(true).await;
    }

    async fn blocks(&self) {
        for seat in [&self.player, &self.other] {
            for (owner, blocked) in [(seat, &self.viewer), (&self.viewer, seat)] {
                let pair = || vec![owner.account.into(), blocked.account.into()];
                sql(
                    self.db,
                    "INSERT INTO central_identity.social_blocks(owner,blocked) VALUES ($1,$2)",
                    pair(),
                )
                .await;
                self.visit(false).await;
                self.offer(&self.player, true).await;
                sql(
                    self.db,
                    "DELETE FROM central_identity.social_blocks WHERE owner=$1 AND blocked=$2",
                    pair(),
                )
                .await;
                self.visit(true).await;
            }
        }
    }

    async fn ai_opponent(&self) {
        sql(
            self.db,
            "INSERT INTO central_identity.ai_players(account_id,kind,profile,label)
             VALUES ($1,'house','house:expert','Synthetic')",
            vec![self.other.account.into()],
        )
        .await;
        self.visit(true).await;
        self.blocks().await;
        sql(
            self.db,
            "DELETE FROM central_identity.ai_players WHERE account_id=$1",
            vec![self.other.account.into()],
        )
        .await;
    }

    async fn wrong_proofs_and_ids(&self) {
        for field in 0..4 {
            let mut ask = self.request.clone();
            match field {
                0 => ask.match_id = id(201),
                1 => ask.game = id(202),
                2 => ask.player = SeatProof::from_bytes([203; 16]),
                _ => ask.viewer = Some(SeatProof::from_bytes([204; 16])),
            }
            self.check(&ask, false).await;
        }
        for person in [&self.player, &self.viewer] {
            for purpose in ["admin", "ranked", "admit"] {
                sql(
                    self.db,
                    "UPDATE central_identity.gateway_sids SET purpose=$2,
                     ranked_match=CASE WHEN $2='ranked' THEN $3::uuid END WHERE sid=$1",
                    vec![
                        person.proof.as_bytes().to_vec().into(),
                        purpose.into(),
                        Uuid::from_bytes(self.request.match_id).into(),
                    ],
                )
                .await;
                self.visit(purpose == "admit").await;
            }
        }
    }

    async fn suspensions(&self) {
        for person in [&self.player, &self.viewer, &self.other] {
            let who = || vec![person.account.into()];
            sql(
                self.db,
                "INSERT INTO central_identity.suspensions(account_id,reason) VALUES ($1,'Synthetic')",
                who(),
            )
            .await;
            self.visit(false).await;
            self.offer(&self.player, person.account == self.viewer.account)
                .await;
            for days in [1, 0] {
                sql(
                    self.db,
                    "UPDATE central_identity.suspensions
                     SET until_day=(now() AT TIME ZONE 'UTC')::date + $2::int WHERE account_id=$1",
                    vec![person.account.into(), days.into()],
                )
                .await;
                self.visit(days == 0).await;
            }
            sql(
                self.db,
                "DELETE FROM central_identity.suspensions WHERE account_id=$1",
                who(),
            )
            .await;
        }
    }

    async fn sessions(&self) {
        for person in [&self.player, &self.viewer] {
            let change = |set: &'static str| async move {
                sql(
                    self.db,
                    &format!("UPDATE central_identity.sessions SET {set} WHERE digest=$1"),
                    vec![person.session.digest().to_vec().into()],
                )
                .await;
            };
            for (set, allowed) in [
                ("credential_revision=credential_revision+1", false),
                ("credential_revision=credential_revision-1", true),
                (
                    "created_at=now()-interval '1 hour',proven_at=NULL,expires_at=now()-interval '1 minute'",
                    false,
                ),
                ("expires_at=now()+interval '10 minutes'", true),
                ("kind='browser'", false),
                (
                    "kind='page',proven_at=created_at,absolute_expires_at=now()+interval '1 hour',page_half=decode(repeat('00',73),'hex')",
                    true,
                ),
                (
                    "kind='native',absolute_expires_at=NULL,page_half=NULL",
                    true,
                ),
            ] {
                change(set).await;
                self.visit(allowed).await;
            }
        }
    }

    async fn browser_play(&self) -> WatchRequest {
        let mut ask = self.request.clone();
        for (person, sid) in [(&self.player, id(205)), (&self.viewer, id(206))] {
            sql(
                self.db,
                "INSERT INTO central_identity.play_sessions
                 (sid,account_id,credential_revision,gateway_id,stream,audience,proven_at,created_at,expires_at)
                 SELECT $1,id,credential_revision,$3,$4,$4,now()-interval '1 hour',
                   now()-interval '1 minute',now()+interval '1 hour'
                 FROM central_identity.accounts WHERE id=$2",
                vec![sid.to_vec().into(), person.account.into(), self.host.into(), ORIGIN.into()],
            )
            .await;
            if person.account == self.player.account {
                ask.player = SeatProof::from_bytes(sid);
            } else {
                ask.viewer = Some(SeatProof::from_bytes(sid));
            }
            self.check(&ask, true).await;
            for (set, allowed) in [
                ("expires_at=now()-interval '1 second'", false),
                ("expires_at=now()+interval '1 hour'", true),
                ("credential_revision=credential_revision+1", false),
                ("credential_revision=credential_revision-1", true),
            ] {
                sql(
                    self.db,
                    &format!("UPDATE central_identity.play_sessions SET {set} WHERE sid=$1"),
                    vec![sid.to_vec().into()],
                )
                .await;
                self.check(&ask, allowed).await;
            }
        }
        ask
    }

    async fn assignment(&self) {
        let matched = Uuid::from_bytes(self.request.match_id);
        for (invalid, restore) in [
            ("ranked_epoch=ranked_epoch+1", "ranked_epoch=ranked_epoch-1"),
            ("lease_until=now()", "lease_until=now()+interval '1 hour'"),
            (
                "state='reserved',deck_a=NULL,deck_b=NULL",
                "state='playing',deck_a='[]',deck_b='[]'",
            ),
            (
                "state='void',deck_a=NULL,deck_b=NULL,finished_at=now()",
                "state='playing',deck_a='[]',deck_b='[]',finished_at=NULL",
            ),
            (
                "state='finished',deck_a=NULL,deck_b=NULL,finished_at=now(),outcome=1",
                "state='playing',deck_a='[]',deck_b='[]',finished_at=NULL,outcome=NULL",
            ),
        ] {
            for (set, allowed) in [(invalid, false), (restore, true)] {
                sql(
                    self.db,
                    &format!("UPDATE central_identity.ranked_matches SET {set} WHERE id=$1"),
                    vec![matched.into()],
                )
                .await;
                self.visit(allowed).await;
                self.offer(&self.player, allowed).await;
            }
        }
        for (set, allowed) in [
            ("seen_at=now()-interval '5 minutes'", false),
            ("seen_at=now(),continuity_since=now()", false),
            ("continuity_since=now()-interval '1 hour'", true),
            ("ranked_epoch=ranked_epoch+1", false),
            ("ranked_epoch=ranked_epoch-1", true),
        ] {
            sql(
                self.db,
                &format!("UPDATE central_identity.ranked_hosts SET {set} WHERE host_id=$1"),
                vec![self.host.into()],
            )
            .await;
            self.visit(allowed).await;
        }
    }

    async fn hosts(&self, denied: &[Token]) {
        for token in denied.iter().chain([&self.player.session]) {
            assert_eq!(
                self.store
                    .ranked_watch(Registered(token), &self.request)
                    .await,
                Err(Error::Rejected)
            );
        }
        let other: Uuid = self
            .db
            .query_one_raw(statement(
                "INSERT INTO central_identity.gateways(official,origin,name,version,website)
             VALUES (true,$1,'Synthetic official','1',$1||'/') RETURNING id",
                vec![OTHER.into()],
            ))
            .await
            .unwrap()
            .unwrap()
            .try_get("", "id")
            .unwrap();
        assert_eq!(
            self.store
                .ranked_watch(Official(OTHER), &self.request)
                .await,
            Err(Error::Rejected)
        );
        verify(self.db, other.into_bytes(), true).await;
        self.store
            .ranked_host(Official(OTHER), HostRequest::Ready { capacity: 0 })
            .await
            .unwrap();
        let player = self
            .store
            .gateway_grant(
                &self.player.session,
                &[OTHER],
                false,
                GatewayPurpose::Admit,
                id(207),
            )
            .await
            .unwrap();
        let viewer = self
            .store
            .gateway_grant(
                &self.viewer.session,
                &[OTHER],
                false,
                GatewayPurpose::Admit,
                id(208),
            )
            .await
            .unwrap();
        let mut ask = self.request.clone();
        ask.player = SeatProof::from_bytes(player.sid);
        self.check(&ask, false).await;
        ask.player = self.player.proof.clone();
        ask.viewer = Some(SeatProof::from_bytes(viewer.sid));
        self.check(&ask, false).await;
        ask.player = SeatProof::from_bytes(player.sid);
        self.answer(Official(OTHER), &ask, false).await;

        let matched = Uuid::from_bytes(ask.match_id);
        for gateway in [other, self.host] {
            sql(
                self.db,
                "UPDATE central_identity.ranked_matches m SET host_id=g.id,origin=g.origin,
                   ranked_epoch=h.ranked_epoch,created_at=clock_timestamp()
                 FROM central_identity.gateways g JOIN central_identity.ranked_hosts h ON h.host_id=g.id
                 WHERE m.id=$1 AND g.id=$2",
                vec![matched.into(), gateway.into()],
            )
            .await;
            self.answer(Official(OTHER), &ask, gateway == other).await;
            self.visit(gateway == self.host).await;
        }

        self.replica(other, &ask).await;
        sql(
            self.db,
            "DELETE FROM central_identity.gateways WHERE id=$1",
            vec![other.into()],
        )
        .await;
    }

    // A replica stays protected even after the second host leaves.
    async fn replica(&self, other: Uuid, ask: &WatchRequest) {
        let matched = Uuid::from_bytes(ask.match_id);
        sql(
            self.db,
            "INSERT INTO central_identity.ranked_replicas
               (match_id,compatibility,phase,standby_id,standby_epoch)
             VALUES ($1,$2,'playing',$3,0)",
            vec![matched.into(), vec![1u8; 32].into(), other.into()],
        )
        .await;
        self.visit(false).await;
        self.offer(&self.player, false).await;
        self.answer(Official(OTHER), ask, false).await;
        sql(
            self.db,
            "UPDATE central_identity.ranked_replicas SET standby_id=NULL,standby_epoch=NULL WHERE match_id=$1",
            vec![matched.into()],
        )
        .await;
        self.visit(false).await;
        sql(
            self.db,
            "DELETE FROM central_identity.ranked_replicas WHERE match_id=$1",
            vec![matched.into()],
        )
        .await;
        self.visit(true).await;
    }

    async fn withdrawal(&self) {
        let tx = self.db.begin().await.unwrap();
        tx.execute_raw(statement(
            "DELETE FROM central_identity.social_contacts WHERE low=least($1::uuid,$2::uuid) AND high=greatest($1,$2)",
            vec![self.player.account.into(), self.viewer.account.into()],
        ))
        .await
        .unwrap();
        // An uncommitted withdrawal has no effect. The very next question
        // after commit sees it, even with both proofs unchanged.
        self.visit(true).await;
        tx.commit().await.unwrap();
        self.visit(false).await;
        self.friends(&self.player, &self.viewer, true).await;
        self.visit(true).await;
    }

    async fn ended(&self) {
        let browser = self.browser_play().await;
        self.store.logout(&self.viewer.session).await.unwrap();
        self.visit(false).await;
        self.offer(&self.player, true).await;
        self.check(&browser, true).await;
        self.store.logout(&self.player.session).await.unwrap();
        self.offer(&self.player, false).await;
        self.check(&browser, true).await;
        ai::forget(self.db, &[self.viewer.account.into_bytes()]).await;
        self.check(&browser, false).await;
        let mut offer = browser;
        offer.viewer = None;
        self.check(&offer, true).await;
        ai::forget(
            self.db,
            &[
                self.player.account.into_bytes(),
                self.other.account.into_bytes(),
            ],
        )
        .await;
        self.check(&offer, false).await;
    }
}

pub(super) async fn run(
    store: &AccountStore,
    db: &DatabaseConnection,
    keys: &ServerKeys,
    host: api::Id,
    credential: &Token,
    denied: &[Token],
) {
    let player = home(store, keys, "watch-player", 1).await;
    let other = home(store, keys, "watch-other", 2).await;
    let viewer = home(store, keys, "watch-viewer", 3).await;
    store
        .ranked_host(Registered(credential), HostRequest::Ready { capacity: 0 })
        .await
        .unwrap();
    let host = Uuid::from_bytes(host);
    let row = db.query_one_raw(statement(
        "INSERT INTO central_identity.ranked_matches(season_id,format,account_a,account_b,
            commitment_a,commitment_b,claimed_a,claimed_b,deck_a,deck_b,start_fingerprint,
            host_id,ranked_epoch,origin,state,game_id)
         SELECT (SELECT id FROM central_identity.ranked_seasons ORDER BY starts_at LIMIT 1),
            'standard',$1,$2,$3,$3,true,true,'[]','[]',$3,g.id,h.ranked_epoch,g.origin,'playing',uuidv7()
         FROM central_identity.gateways g JOIN central_identity.ranked_hosts h ON h.host_id=g.id
         WHERE g.id=$4 RETURNING id,game_id",
        vec![player.account.into(), other.account.into(), vec![1u8; 32].into(), host.into()],
    )).await.unwrap().unwrap();
    let request = WatchRequest {
        match_id: row.try_get::<Uuid>("", "id").unwrap().into_bytes(),
        game: row.try_get::<Uuid>("", "game_id").unwrap().into_bytes(),
        player: player.proof.clone(),
        viewer: Some(viewer.proof.clone()),
    };
    let duel = Duel {
        db,
        store,
        host,
        credential,
        player,
        other,
        viewer,
        request,
    };
    let audits = || {
        ai::count(
            db,
            "SELECT count(*) AS n FROM central_identity.audit_events",
            vec![],
        )
    };
    let before = audits().await;
    apart(|| duel.seats_and_friends()).await;
    apart(|| duel.blocks()).await;
    apart(|| duel.ai_opponent()).await;
    apart(|| duel.wrong_proofs_and_ids()).await;
    apart(|| duel.suspensions()).await;
    apart(|| duel.sessions()).await;
    apart(|| duel.assignment()).await;
    apart(|| duel.hosts(denied)).await;
    apart(|| duel.withdrawal()).await;
    assert_eq!(audits().await, before);
    for person in [&duel.player, &duel.viewer] {
        assert_eq!(rows_naming(db, *person.proof.as_bytes()).await, 1);
    }
    apart(|| duel.ended()).await;
}
