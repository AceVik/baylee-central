//! How a play session ends: signing out on the website it was started from, the
//! account page, a new password, a reset, a deleted account and a disabled gateway,
//! each a numbered revocation; and what does not end it.
use super::{
    Error, Identity, ONE, Play, Session, TWO, Token, Uuid, approve, browser, count, id, refused,
    sql,
};
use central_api::{reset_code::ResetCode, wire::ResetVault};
use central_postgres::RefreshOutcome;

pub(super) async fn run(play: &Play<'_>, first: [u8; 16], second: [u8; 16]) {
    signing_out_ends_what_was_started_there(play).await;
    signing_out_by_the_refresh_token_ends_the_same(play).await;
    a_website_session_that_is_replaced_or_runs_out_ends_nothing(play).await;
    a_rotated_cookie_goes_on_with_them(play).await;
    the_account_page_ends_one(play).await;
    a_new_password_ends_all(play).await;
    a_reset_ends_all(play).await;
    a_deleted_account_ends_all(play).await;
    a_disabled_gateway_ends_its_own(play, first).await;
    an_owner_s_deleted_gateway_ends_its_own(play, second).await;
}

/// The account has no code and no session left, and each gateway learned its `sid`.
async fn all_ended(play: &Play<'_>, identity: Identity, held: [[u8; 16]; 2], before: [u64; 2]) {
    assert_eq!(play.held(identity).await, (0, 0));
    for (at, sid, after) in [
        (&play.one, held[0], before[0]),
        (&play.two, held[1], before[1]),
    ] {
        assert_eq!(play.revoked(at, after).await, [sid]);
        assert_eq!(refused(play.refresh(at, sid).await), Some(Error::Rejected));
    }
}

/// A play session at each gateway and an open code, and where the streams stand.
async fn playing(play: &Play<'_>, cookie: &Token) -> (Token, [[u8; 16]; 2], [u64; 2]) {
    let held = [
        play.begin(cookie, &play.one).await,
        play.begin(cookie, &play.two).await,
    ];
    let code = play.code(cookie, &play.one).await;
    let before = [play.last(&play.one).await, play.last(&play.two).await];
    (code, held, before)
}

async fn signing_out_ends_what_was_started_there(play: &Play<'_>) {
    let (identity, cookie) = play.player("play-signout").await;
    let (code, held, before) = playing(play, &cookie).await;
    play.store.logout(Session::Browser(&cookie)).await.unwrap();
    all_ended(play, identity, held, before).await;
    assert_eq!(
        refused(play.redeem(&play.one, &code).await),
        Some(Error::Rejected),
        "its codes went with it"
    );
    // A stranger's sign-out, or the client's, ends nothing of this account's.
    let cookie = browser(play.store, identity).await;
    let held = play.begin(&cookie, &play.one).await;
    play.store
        .logout(Session::Browser(&Token::generate().unwrap()))
        .await
        .unwrap();
    play.store.logout(&cookie).await.unwrap();
    play.refresh(&play.one, held).await.unwrap();
}

/// The access token lasts a quarter of an hour, the refresh token days. The second alone
/// signs out as the first does, also when the website's session itself ran out meanwhile, when
/// the answer to the last renewal was lost, and beside a renewal under way.
async fn signing_out_by_the_refresh_token_ends_the_same(play: &Play<'_>) {
    let token = || Token::generate().unwrap();
    let cases = ["plain", "lapsed", "lost answer", "beside a renewal"];
    for (number, case) in cases.into_iter().enumerate() {
        let (identity, _) = play.player(&format!("play-late-{number}")).await;
        let credential = play.store.credential(identity).await.unwrap().unwrap();
        let (cookie, refresh) = (token(), token());
        play.store
            .issue_browser_session_with_refresh(&credential, &cookie, &refresh, None)
            .await
            .unwrap();
        let (_, held, before) = playing(play, &cookie).await;
        // Another's, or an access token in its place, ends nothing and is told nothing.
        for other in [&token(), &cookie] {
            assert_eq!(play.store.logout_refresh(other).await.unwrap(), None);
        }
        assert_eq!(play.held(identity).await, (1, 2));
        let (next, next_refresh) = (token(), token());
        match case {
            "lapsed" => {
                sql(
                    play.operator,
                    "UPDATE central_identity.sessions
                     SET created_at = created_at - interval '1 hour',
                         expires_at = pg_catalog.clock_timestamp() - interval '1 second',
                         absolute_expires_at = absolute_expires_at - interval '1 hour'
                     WHERE account_id = $1",
                    vec![id(identity)],
                )
                .await;
            }
            "lost answer" => {
                play.store
                    .refresh_browser_session(&refresh, &next, &next_refresh)
                    .await
                    .unwrap();
            }
            _ => {}
        }
        let ended = if case == "beside a renewal" {
            let (renewed, ended) = tokio::join!(
                play.store
                    .refresh_browser_session(&refresh, &next, &next_refresh),
                play.store.logout_refresh(&refresh)
            );
            renewed.unwrap();
            ended.unwrap()
        } else {
            play.store.logout_refresh(&refresh).await.unwrap()
        };
        assert!(ended.is_some(), "{case}");
        all_ended(play, identity, held, before).await;
        assert_eq!(
            count(
                play.operator,
                "SELECT count(*) AS n FROM central_identity.sessions WHERE account_id = $1",
                vec![id(identity)],
            )
            .await,
            0,
            "{case}"
        );
        assert_eq!(play.store.logout_refresh(&refresh).await.unwrap(), None);
    }
}

/// Running out, and another sign-in elsewhere, leave a game in progress; the code
/// goes with the website session all the same.
async fn a_website_session_that_is_replaced_or_runs_out_ends_nothing(play: &Play<'_>) {
    let (identity, cookie) = play.player("play-replaced").await;
    let held = play.begin(&cookie, &play.one).await;
    let code = play.code(&cookie, &play.two).await;
    sql(
        play.operator,
        "UPDATE central_identity.sessions SET created_at = created_at - interval '1 hour',
             expires_at = pg_catalog.clock_timestamp() - interval '1 second' WHERE account_id = $1",
        vec![id(identity)],
    )
    .await;
    play.refresh(&play.one, held).await.unwrap();
    // Another browser signs in: it knows nothing of the first one's cookie, so its
    // sign-out is not the first one's.
    let elsewhere = browser(play.store, identity).await;
    assert_eq!(play.held(identity).await, (0, 1), "the code went");
    assert_eq!(
        refused(play.redeem(&play.two, &code).await),
        Some(Error::Rejected)
    );
    play.store
        .logout(Session::Browser(&elsewhere))
        .await
        .unwrap();
    play.refresh(&play.one, held).await.unwrap();
    // The same browser signs in again (the page asks for the password): its sign-out
    // still ends what it started before.
    let cookie = browser(play.store, identity).await;
    let held = play.begin(&cookie, &play.one).await;
    let credential = play.store.credential(identity).await.unwrap().unwrap();
    let again = Token::generate().unwrap();
    play.store
        .issue_browser_session(&credential, &again, Some(&cookie))
        .await
        .unwrap();
    play.refresh(&play.one, held).await.unwrap();
    let before = play.last(&play.one).await;
    play.store.logout(Session::Browser(&again)).await.unwrap();
    assert_eq!(play.revoked(&play.one, before).await, [held]);
}

/// A website session's cookie rotates every quarter of an hour; codes and play
/// sessions go on under the new one. A refresh token used twice ends them: two hold
/// that website session.
async fn a_rotated_cookie_goes_on_with_them(play: &Play<'_>) {
    let (identity, _) = play.player("play-rotated").await;
    let credential = play.store.credential(identity).await.unwrap().unwrap();
    let token = || Token::generate().unwrap();
    let (cookie, refresh) = (token(), token());
    play.store
        .issue_browser_session_with_refresh(&credential, &cookie, &refresh, None)
        .await
        .unwrap();
    let held = play.begin(&cookie, &play.one).await;
    let code = play.code(&cookie, &play.two).await;
    let (next, next_refresh) = (token(), token());
    assert!(matches!(
        play.store
            .refresh_browser_session(&refresh, &next, &next_refresh)
            .await
            .unwrap(),
        RefreshOutcome::Refreshed { .. }
    ));
    let other = play.redeem(&play.two, &code).await.unwrap().grant.sid;
    let before = [play.last(&play.one).await, play.last(&play.two).await];
    assert!(matches!(
        play.store
            .refresh_browser_session(&refresh, &token(), &token())
            .await
            .unwrap(),
        RefreshOutcome::Reused { .. }
    ));
    all_ended(play, identity, [held, other], before).await;
}

async fn the_account_page_ends_one(play: &Play<'_>) {
    let (identity, cookie) = play.player("play-page").await;
    let (_, stranger) = play.player("play-page-other").await;
    let (_, held, before) = playing(play, &cookie).await;
    let listed = play
        .store
        .owner_play_sessions(Session::Browser(&cookie))
        .await
        .unwrap();
    assert_eq!(
        listed
            .iter()
            .map(|session| session.origin.as_str())
            .collect::<Vec<_>>(),
        [TWO, ONE],
        "newest first"
    );
    assert_eq!(
        play.store
            .owner_play_sessions(Session::Browser(&stranger))
            .await
            .unwrap(),
        []
    );
    // Another account's page ends nothing here, and is not told so.
    play.store
        .end_owner_play(Session::Browser(&stranger), listed[1].id)
        .await
        .unwrap();
    assert_eq!(play.last(&play.one).await, before[0]);
    for _ in 0..2 {
        play.store
            .end_owner_play(Session::Browser(&cookie), listed[1].id)
            .await
            .unwrap();
    }
    assert_eq!(play.revoked(&play.one, before[0]).await, [held[0]]);
    play.refresh(&play.two, held[1]).await.unwrap();
    assert_eq!(play.held(identity).await.1, 1);
    // No website session, no page.
    let nobody = Token::generate().unwrap();
    assert_eq!(
        refused(
            play.store
                .owner_play_sessions(Session::Browser(&nobody))
                .await
        ),
        Some(Error::Rejected)
    );
    assert_eq!(
        refused(
            play.store
                .end_owner_play(Session::Browser(&nobody), listed[0].id)
                .await
        ),
        Some(Error::Rejected)
    );
}

async fn a_new_password_ends_all(play: &Play<'_>) {
    let (identity, cookie) = play.player("play-password").await;
    let (code, held, before) = playing(play, &cookie).await;
    let credential = play.store.credential(identity).await.unwrap().unwrap();
    let new = super::super::register::credentials(play.keys, identity);
    let next = Token::generate().unwrap();
    play.store
        .change_password(
            Session::Browser(&cookie),
            &credential,
            &new.upload,
            &new.wrapped,
            Session::Browser(&next),
        )
        .await
        .unwrap();
    all_ended(play, identity, held, before).await;
    assert_eq!(
        refused(play.redeem(&play.one, &code).await),
        Some(Error::Rejected)
    );
    // The browser that changed it plays on once it asks again.
    play.begin(&next, &play.one).await;
}

async fn a_reset_ends_all(play: &Play<'_>) {
    let (identity, cookie) = play.player("play-reset").await;
    let (_, held, before) = playing(play, &cookie).await;
    let digest = ResetCode::generate().unwrap().digest();
    sql(
        play.operator,
        "UPDATE central_identity.accounts SET reset_digest = $2,
             reset_expires = pg_catalog.clock_timestamp() + interval '1 hour' WHERE id = $1",
        vec![id(identity), digest.to_vec().into()],
    )
    .await;
    assert_eq!(
        play.held(identity).await,
        (1, 2),
        "a code alone ends nothing"
    );
    let credential = play.store.credential(identity).await.unwrap().unwrap();
    let new = super::super::register::credentials(play.keys, identity);
    play.store
        .finish_reset(
            &credential,
            &digest,
            &new.upload,
            &new.wrapped,
            &ResetVault::Keep,
        )
        .await
        .unwrap();
    all_ended(play, identity, held, before).await;
}

async fn a_deleted_account_ends_all(play: &Play<'_>) {
    let (identity, cookie) = play.player("play-deleted").await;
    let (_, held, before) = playing(play, &cookie).await;
    let (credential, _) = play
        .store
        .deletion_start(Session::Browser(&cookie))
        .await
        .unwrap();
    play.store
        .delete_account(Session::Browser(&cookie), &credential)
        .await
        .unwrap();
    all_ended(play, identity, held, before).await;
}

/// An administrator's decision ends what stands at that gateway and no other, also
/// when it is the previous release that writes it: the trigger is the database's.
async fn a_disabled_gateway_ends_its_own(play: &Play<'_>, first: [u8; 16]) {
    let (identity, cookie) = play.player("play-disabled").await;
    let (code, held, before) = playing(play, &cookie).await;
    approve(play.operator, first, false).await;
    assert_eq!(play.held(identity).await, (0, 1));
    assert!(play.revoked(&play.one, before[0]).await.contains(&held[0]));
    assert_eq!(play.last(&play.two).await, before[1]);
    play.refresh(&play.two, held[1]).await.unwrap();
    for refusal in [
        refused(play.redeem(&play.one, &code).await),
        refused(play.refresh(&play.one, held[0]).await),
        refused(play.store.end_play(play.one.at(), held[0]).await),
    ] {
        assert_eq!(refusal, Some(Error::Rejected));
    }
    approve(play.operator, first, true).await;
    play.begin(&cookie, &play.one).await;
    assert_eq!(
        count(
            play.operator,
            "SELECT count(*) AS n FROM central_identity.play_sessions WHERE gateway_id = $1",
            vec![Uuid::from_bytes(first).into()],
        )
        .await,
        1,
        "only the one begun since"
    );
}

async fn an_owner_s_deleted_gateway_ends_its_own(play: &Play<'_>, second: [u8; 16]) {
    let (_, cookie) = play.player("play-closed").await;
    let held = play.begin(&cookie, &play.two).await;
    let before = play.last(&play.two).await;
    let owner = {
        let identity = play.store.discover("play-owner").await.unwrap().unwrap();
        browser(play.store, identity).await
    };
    play.store.delete_own_gateway(&owner, second).await.unwrap();
    assert!(play.revoked(&play.two, before).await.contains(&held));
    assert_eq!(
        refused(play.refresh(&play.two, held).await),
        Some(Error::Rejected)
    );
    // The address is free for another gateway, which inherits nothing.
    super::gateway(play.store, play.operator, &owner, TWO, false).await;
    assert_eq!(
        refused(play.refresh(&play.two, held).await),
        Some(Error::Rejected)
    );
}
