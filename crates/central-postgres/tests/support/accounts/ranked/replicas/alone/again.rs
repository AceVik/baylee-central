//! A choice whose answer the player never got, sent again after the leader was
//! lost: the same command, for the same head, under the generation that is now.
use super::*;

/// What the first seat chose at `expected`.
fn choice(fence: r::Fence, expected: r::Head, command: u8) -> r::SeatRequest {
    r::SeatRequest::Submit {
        fence,
        expected,
        command_id: super::super::super::id(command),
        body: r::CommandBytes::new(vec![0x61, 0x07]).unwrap(),
    }
}

async fn journalled(table: &Table<'_>, matched: api::Id) -> usize {
    rows(
        table,
        "SELECT position FROM central_identity.ranked_commands WHERE match_id=$1",
        matched,
    )
    .await
    .len()
}

/// Central took the choice, its receipt is lost and so is the leader. Refused
/// for its generation, the choice is offered again: before its certificate and
/// after it, it is the one input that Central has.
pub(super) async fn run(table: &Table<'_>) {
    let live = open(table, 39).await;
    let (matched, opening, next) = (live.fence.match_id, live.opening, live.witness);
    let head = input(table, &live, live.fence, live.leader, opening).await;
    let receipt = r::SeatResponse::Receipt {
        command_id: super::super::super::id(1),
        position: 1,
    };
    gone(table, live.leader, matched, Deadline::Leader).await;
    let status = table.status(matched).await;
    let fence = status.fence;
    assert!(fence.generation > live.fence.generation);
    assert_eq!((status.host_id, status.head), (next.id, opening));
    let [player, other] = live.seats;
    let refused = table.seat(player, choice(live.fence, opening, 1)).await;
    assert_eq!(refused.unwrap_err(), Error::Conflict);
    let again = table.seat(player, choice(fence, opening, 1)).await;
    assert_eq!(again.unwrap(), receipt);

    // The certificate comes between the refusal and another attempt.
    vote(table, next, fence, opening).await.unwrap();
    paused_for(table, matched, 30).await;
    pulse(table, next, fence).await.unwrap();
    vote(table, next, fence, head).await.unwrap();
    agreed(table, matched, head, &[next]).await;
    let again = table.seat(player, choice(fence, opening, 1)).await;
    assert_eq!(again.unwrap(), receipt);
    assert_eq!(table.status(matched).await.head, head);
    assert_eq!(journalled(table, matched).await, 1);

    let last = input(table, &live, fence, next, head).await;
    let elsewhere = r::Head {
        chain: [9; 32],
        ..opening
    };
    // The match has moved on: a choice that Central never had is no answer any
    // more, and one that it had is none to another question, nor the opponent's.
    for (who, late) in [
        (player, choice(fence, opening, 9)),
        (player, choice(fence, head, 1)),
        (player, choice(fence, elsewhere, 1)),
        (other, choice(fence, opening, 1)),
    ] {
        let refused = table.seat(who, late).await;
        assert_eq!(refused.unwrap_err(), Error::Conflict);
    }
    assert_eq!(journalled(table, matched).await, 2);
    let result = attestation(fence, last, 8, Some(api::Outcome::Draw));
    next.host(table.store, result).await.unwrap();
    assert_eq!(table.receipt_count(matched).await, 2);
}
