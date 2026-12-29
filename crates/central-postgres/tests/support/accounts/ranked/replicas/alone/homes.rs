//! Which host a match gets that has to do with one.
use super::super::{BUILD, Node, Table, api, participants, r, updates::NEXT};
use central_api::wire::GatewayPurpose;

const OTHER: r::Digest = [0xd4; 32];

/// The host of the next match, which ends at once.
async fn chosen(table: &Table<'_>, neutral: &Node, key: u16) -> api::Id {
    let given = table.start_pair(key).await;
    let status = table.status(given.match_id).await;
    assert_eq!(status.phase, r::Phase::Single);
    let host = if given.host_id == neutral.id {
        neutral
    } else {
        table.host(given.host_id)
    };
    table
        .store
        .ranked_host(
            super::super::Registered(&host.token),
            api::HostRequest::Void {
                match_id: given.match_id,
            },
        )
        .await
        .unwrap();
    participants::closed(table, given.match_id).await;
    given.host_id
}

async fn at_home(table: &Table<'_>, seat: usize, home: &Node, sid: u8) {
    table
        .store
        .gateway_grant(
            table.seats[seat].1,
            &[home.origin],
            true,
            GatewayPurpose::Admit,
            super::super::super::id(sid),
        )
        .await
        .unwrap();
}

pub(super) async fn run(table: &Table<'_>) {
    let neutral = Node::register(
        table.store,
        table.db,
        table.observer,
        "https://ranked-second-observer.example",
    )
    .await;
    for host in [&table.sibling, &table.second, &neutral] {
        host.ready(table.store, 0, BUILD).await;
    }
    // The first belongs to a player and was heard last, and still the one that
    // belongs to neither is taken. Without any such host, the player's is.
    table.outsider.ready(table.store, 2, OTHER).await;
    table.first.ready(table.store, 2, BUILD).await;
    assert_eq!(chosen(table, &neutral, 18).await, table.outsider.id);
    table.outsider.ready(table.store, 0, OTHER).await;
    table.first.ready(table.store, 2, BUILD).await;
    assert_eq!(chosen(table, &neutral, 22).await, table.first.id);
    table.first.ready(table.store, 0, BUILD).await;

    // Two of neither. One player at home with a build does not choose it; both do.
    let both = async || {
        table.outsider.ready(table.store, 2, NEXT).await;
        table.second.ready(table.store, 0, NEXT).await;
        neutral.ready(table.store, 2, OTHER).await;
    };
    at_home(table, 0, &table.second, 26).await;
    both().await;
    assert_eq!(chosen(table, &neutral, 25).await, neutral.id);
    at_home(table, 1, &table.second, 27).await;
    both().await;
    assert_eq!(chosen(table, &neutral, 28).await, table.outsider.id);
    neutral.ready(table.store, 0, OTHER).await;
    table.outsider.ready(table.store, 0, BUILD).await;
}
