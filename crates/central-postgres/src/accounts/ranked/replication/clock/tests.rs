use super::policy::{DECISION_MS, Due, State};
use central_api::ranked::replica::clock::{ClockEvent, Reason};

struct Game {
    clock: State,
    now: i64,
    native: u8,
    attached: u8,
}

impl Game {
    fn new(question: [Option<u64>; 2]) -> Self {
        let mut game = Self {
            clock: State::default(),
            now: 2_000_000,
            native: 3,
            attached: 3,
        };
        game.clock.generation(1);
        game.clock.certify(question);
        game.report();
        assert_eq!(game.clock.tick(game.now, true), None);
        game
    }
    fn report(&mut self) {
        self.clock.host(self.now, self.attached);
        for seat in 0..2 {
            self.clock
                .seat(self.now, seat, self.native & (1 << seat) != 0);
        }
    }
    fn pass(&mut self, mut ms: i64) -> Option<Due> {
        while ms > 0 {
            let step = ms.min(5_000);
            self.now += step;
            if let Some(due) = self.clock.tick(self.now, true) {
                return Some(due);
            }
            self.report();
            self.clock.tick(self.now, true);
            ms -= step;
        }
        None
    }
    fn hold(&mut self, held: bool) {
        self.clock.hold(held, true, self.now);
    }
    fn presence(&mut self, native: u8, attached: u8) {
        self.native = native;
        self.attached = attached;
        self.report();
        self.clock.tick(self.now, true);
    }
}

fn loss(seat: u8, token: u64, reason: Reason) -> Due {
    Due::Concede(ClockEvent::new(seat, token, reason).unwrap())
}

#[test]
fn other_seat_progress_and_repeated_renders_preserve_the_current_question() {
    let mut game = Game::new([Some(7), Some(7)]);
    assert_eq!(game.pass(DECISION_MS / 2 - 1), None);
    game.clock.certify([Some(7), Some(8)]);
    assert_eq!(game.pass(DECISION_MS / 2 - 1), None);
    game.clock.certify([Some(7), Some(8)]);
    assert_eq!(game.pass(1), None);
    assert_eq!(game.pass(1), Some(loss(0, 7, Reason::Decision)));
}

#[test]
fn a_new_decision_starts_fresh_and_simultaneous_deadlines_are_neutral() {
    let mut game = Game::new([Some(2), None]);
    assert_eq!(game.pass(DECISION_MS - 1), None);
    game.clock.certify([Some(3), Some(4)]);
    assert_eq!(game.pass(DECISION_MS - 1), None);
    assert_eq!(game.pass(1), Some(Due::Void));
}

#[test]
fn an_outage_and_fenced_recovery_preserve_the_unspent_decision_time() {
    let mut game = Game::new([None, Some(55)]);
    assert_eq!(game.pass(DECISION_MS - 40_000), None);
    game.clock.suspend();
    game.now += 123_456_789;
    assert_eq!(game.clock.tick(game.now, false), None);
    game.clock.generation(2);
    game.report();
    game.clock.certify([None, Some(55)]);
    assert_eq!(game.clock.tick(game.now, true), None);
    assert_eq!(game.pass(39_999), None);
    assert_eq!(game.pass(1), Some(loss(1, 55, Reason::Decision)));
}

#[test]
fn disconnected_time_accumulates_for_the_same_question_without_shortening_a_fresh_grace() {
    let mut game = Game::new([Some(6), None]);
    assert_eq!(game.pass(DECISION_MS - 1_000), None);
    game.presence(2, 2);
    assert_eq!(game.pass(45_000), None);
    game.presence(3, 3);
    assert_eq!(game.pass(450), None);
    game.presence(2, 2);
    assert_eq!(game.pass(14_999), None);
    assert_eq!(game.pass(1), Some(loss(0, 6, Reason::Disconnected)));
}

#[test]
fn a_single_party_cannot_accelerate_the_other_players_concession() {
    for (native, attached) in [(3, 2), (2, 3)] {
        let mut game = Game::new([Some(9), None]);
        game.presence(native, attached);
        assert_eq!(game.pass(DECISION_MS - 1), None);
        assert_eq!(game.pass(1), Some(loss(0, 9, Reason::Decision)));
    }
}

#[test]
fn both_away_voids_and_an_unasked_disconnect_waits_until_a_real_question() {
    let mut game = Game::new([None, Some(3)]);
    game.presence(2, 2);
    assert_eq!(game.pass(75_000), None);
    game.clock.certify([Some(5), None]);
    assert_eq!(
        game.clock.tick(game.now, true),
        Some(loss(0, 5, Reason::Disconnected))
    );
    let mut game = Game::new([Some(4), None]);
    game.presence(0, 0);
    assert_eq!(game.pass(59_999), None);
    assert_eq!(game.pass(1), Some(Due::Void));
}

#[test]
fn missing_admission_voids_without_a_winner_and_late_pulses_never_catch_up() {
    let mut game = Game::new([Some(1), None]);
    game.clock = State::default();
    game.presence(1, 1);
    game.clock.certify([Some(1), None]);
    game.clock.tick(game.now, true);
    assert_eq!(game.pass(59_999), None);
    assert_eq!(game.pass(1), Some(Due::Void));
    let mut game = Game::new([Some(1), None]);
    assert_eq!(game.pass(DECISION_MS - 5_000), None);
    game.now += 90_000;
    assert_eq!(game.clock.tick(game.now, true), None);
    game.report();
    assert_eq!(game.clock.tick(game.now, true), None);
    assert_eq!(game.pass(4999), None);
    assert_eq!(game.pass(1), Some(loss(0, 1, Reason::Decision)));
}

#[test]
fn a_lease_alone_cannot_order_a_loss_and_recovery_refunds_the_unconfirmed_tail() {
    let mut game = Game::new([Some(31), None]);
    assert_eq!(game.pass(DECISION_MS - 10_000), None);
    let last_both = game.now;
    let due = game.pass(10_000);
    assert_eq!(due, Some(loss(0, 31, Reason::Decision)));
    assert_eq!(game.clock.witnessed(due, game.now, last_both), None);
    assert!(!game.clock.actionable());
    assert_eq!(game.clock.witnessed(None, game.now, last_both), None);
    assert_eq!(game.clock.witnessed(due, game.now, game.now - 1), None);
    assert_eq!(game.clock.witnessed(due, game.now, game.now), due);
    game.clock.refund_unwitnessed(last_both);
    game.clock.suspend();
    let frozen = game.clock.view().unwrap();
    assert!(!frozen.running);
    assert_eq!(frozen.decision_secs, [Some(10), None]);
    game.now += 900_000;
    game.report();
    game.clock.tick(game.now, true);
    assert!(game.clock.actionable());
    assert_eq!(game.pass(9_999), None);
    assert_eq!(game.pass(1), due);
}

#[test]
fn absent_primary_socket_observations_cannot_keep_a_healthy_match_alive_forever() {
    let mut clock = State::default();
    clock.certify([Some(3), None]);
    assert_eq!(clock.tick(17, true), None);
    assert_eq!(clock.tick(60_016, true), None);
    assert_eq!(clock.tick(60_017, true), Some(Due::Void));
    let mut game = Game::new([Some(3), None]);
    game.now += 16_000;
    assert_eq!(game.clock.tick(game.now, true), None);
    assert!(!game.clock.view().unwrap().running);
    assert_eq!(game.clock.tick(game.now + 299_999, true), None);
    assert_eq!(game.clock.tick(game.now + 300_000, true), Some(Due::Void));
    assert_eq!(game.clock.tick(game.now + 300_001, false), None);
}

#[test]
fn native_heartbeat_expiration_splits_an_irregular_sample_at_the_exact_millisecond() {
    for cadence in [997, 4_321, 7_531, 12_011] {
        let mut game = Game::new([Some(17), None]);
        let origin = game.now;
        // The primary already saw a disconnect, but the account's last
        // positive observation remains valid for another fifteen seconds.
        game.clock.host(origin, 2);
        while game.now < origin + 74_999 {
            game.now = (game.now + cadence).min(origin + 74_999);
            assert_eq!(game.clock.tick(game.now, true), None);
            game.clock.host(game.now, 2);
        }
        assert_eq!(
            game.clock.tick(origin + 75_000, true),
            Some(loss(0, 17, Reason::Disconnected))
        );
    }
}

#[test]
fn a_question_gets_five_minutes_as_baylees_ranked_preset_says() {
    // `RANKED_DECISION_SECS` in baylee-core, which a single host counts.
    assert_eq!(DECISION_MS, 300_000);
    let mut game = Game::new([Some(12), None]);
    assert_eq!(game.clock.view().unwrap().decision_secs, [Some(300), None]);
    assert_eq!(game.pass(299_999), None);
    assert_eq!(game.pass(1), Some(loss(0, 12, Reason::Decision)));
}

#[test]
fn decision_time_ends_with_the_receipt_and_goes_on_with_the_certificate() {
    let mut game = Game::new([Some(41), Some(42)]);
    assert_eq!(game.pass(20_000), None);
    game.hold(true);
    // Whatever certification takes: neither player could answer meanwhile.
    assert_eq!(game.pass(400_000), None);
    let held = game.clock.view().unwrap();
    assert_eq!(held.decision_secs, [Some(280), Some(280)]);
    assert!(!held.running);
    game.clock.certify([Some(43), Some(42)]);
    game.hold(false);
    assert_eq!(game.pass(5_000), None);
    let next = game.clock.view().unwrap();
    assert_eq!(next.decision_secs, [Some(295), Some(275)]);
    assert!(next.running);
}

#[test]
fn a_held_input_stops_no_absence_and_leaves_no_time_to_refund() {
    let mut game = Game::new([Some(51), None]);
    assert_eq!(game.pass(10_000), None);
    let last_both = game.now;
    assert_eq!(game.pass(20_000), None);
    game.hold(true);
    game.presence(1, 1);
    assert_eq!(game.pass(25_000), None);
    let held = game.clock.view().unwrap();
    assert!(held.running);
    assert_eq!(held.reconnect_secs, [None, Some(35)]);
    // The twenty seconds after the last pulse of both, and not the hold's too.
    game.clock.refund_unwitnessed(last_both);
    assert_eq!(game.clock.view().unwrap().decision_secs, [Some(290), None]);
}

#[test]
fn a_clock_stored_by_the_release_before_goes_on() {
    let mut game = Game::new([Some(61), Some(62)]);
    assert_eq!(game.pass(20_000), None);
    let stored = String::from_utf8(central_api::encode(&game.clock).unwrap()).unwrap();
    let added = format!(
        r#","held":false,"thought_through":{},"held_since":null"#,
        game.now
    );
    let before = stored.replace(&added, "");
    assert_ne!(before, stored);
    game.clock = central_api::decode(before.as_bytes()).unwrap();
    assert_eq!(game.pass(5_000), None);
    let view = game.clock.view().unwrap();
    assert_eq!(view.decision_secs, [Some(275), Some(275)]);
}

#[test]
fn an_input_waits_forty_five_seconds_of_play_and_no_longer() {
    let mut game = Game::new([Some(71), None]);
    game.hold(true);
    assert_eq!(game.pass(44_999), None);
    game.hold(true);
    assert!(!game.clock.late(game.now));
    assert!(game.clock.late(game.now + 1));
    // The certificate ends the wait, and the next input has its own.
    game.hold(false);
    assert!(!game.clock.late(game.now + 100_000));
    game.hold(true);
    assert!(!game.clock.late(game.now + 44_999));
    assert!(game.clock.late(game.now + 45_000));

    // A pause with the input still open does not count, whether the hosts keep
    // their term or get a new one, and from its end they have the whole time.
    for generation in [1, 2] {
        game.hold(true);
        game.clock.generation(generation);
        game.clock.suspend();
        for _ in 0..2 {
            game.clock.hold(true, false, game.now);
            game.now += 200_000;
            assert!(!game.clock.late(game.now));
        }
        game.hold(true);
        assert!(!game.clock.late(game.now + 44_999));
        assert!(game.clock.late(game.now + 45_000));
    }
}
