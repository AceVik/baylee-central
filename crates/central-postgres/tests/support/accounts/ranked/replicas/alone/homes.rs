//! Which host a match gets that has to do with one, and which two.
use super::{
    super::{
        BUILD, Node, Table, api, participants, r,
        updates::{NEXT, place},
    },
    belongs,
    owners::as_central,
};
use central_api::wire::GatewayPurpose;
use sea_orm::{ConnectionTrait, prelude::Uuid};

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

/// The leader and the second host of the next match, which ends at once.
async fn pair(table: &Table<'_>, key: u16) -> [api::Id; 2] {
    let given = table.start_pair(key).await;
    let second = place(table, given.match_id).await.0.expect("two hosts");
    let over = format!(
        "UPDATE central_identity.ranked_matches SET lease_until=clock_timestamp() WHERE id='{}'",
        Uuid::from_bytes(given.match_id)
    );
    table.db.execute_unprepared(&over).await.unwrap();
    let status = table.status(given.match_id).await;
    assert_eq!(status.phase, r::Phase::Void);
    [given.host_id, second.into_bytes()]
}

fn same(hosts: [&Node; 4]) -> [(&Node, r::Digest); 4] {
    hosts.map(|host| (host, BUILD))
}

/// Central's own gateway comes first, then two hosts of neither player, then a
/// pair that one of neither leads, and only then two of the players' own,
/// whichever was heard last.
async fn pairs(table: &Table<'_>, neutral: &Node) {
    let (own, other) = (&table.first, &table.second);
    belongs(table, neutral, table.operators[0]).await;
    let everyone = [own, other, &table.sibling, &table.outsider, neutral];
    let only = async |hosts: &[(&Node, r::Digest)], away: &[&Node]| {
        for host in away {
            host.ready(table.store, 0, BUILD).await;
        }
        // The last is the one that would be taken if nothing else counted.
        for (host, build) in hosts {
            host.ready(table.store, 2, *build).await;
        }
    };
    let offer = async |hosts: &[(&Node, r::Digest)]| only(hosts, &everyone).await;
    offer(&same([&table.outsider, neutral, own, other])).await;
    let mut two = pair(table, 393).await;
    two.sort_unstable();
    let mut wanted = [table.outsider.id, neutral.id];
    wanted.sort_unstable();
    assert_eq!(two, wanted);

    offer(&same([&table.outsider, own, other, own])).await;
    let mixed = pair(table, 396).await;
    assert_eq!(mixed[0], table.outsider.id);
    assert!([own.id, other.id].contains(&mixed[1]));

    // The same between builds: two of the players' own on the one, a mixed pair
    // on the other, and then two of neither beside a mixed pair.
    offer(&[
        (&table.outsider, NEXT),
        (&table.sibling, NEXT),
        (own, BUILD),
        (other, BUILD),
    ])
    .await;
    let mixed = pair(table, 399).await;
    assert_eq!(mixed, [table.outsider.id, table.sibling.id]);
    belongs(table, &table.sibling, table.operators[1]).await;
    offer(&[
        (neutral, NEXT),
        (&table.sibling, NEXT),
        (&table.outsider, BUILD),
        (own, BUILD),
    ])
    .await;
    let two = pair(table, 402).await;
    assert!(two.contains(&neutral.id) && two.contains(&table.sibling.id));
    belongs(table, &table.sibling, table.seats[0].0).await;

    // Central's own gateway leads wherever there is a second host for it: one of
    // neither player if there is one, else a player's, and before two of neither.
    offer(&[]).await;
    as_central(table, neutral, async |official| {
        let central = async |others: &[(&Node, r::Digest)]| {
            official.ready(table.store, 2, BUILD).await;
            only(others, &everyone[..4]).await;
        };
        central(&[(&table.outsider, BUILD), (own, BUILD), (other, BUILD)]).await;
        let first = pair(table, 408).await;
        assert_eq!(first, [official.id, table.outsider.id]);
        belongs(table, &table.sibling, table.operators[1]).await;
        central(&[
            (own, BUILD),
            (&table.outsider, NEXT),
            (&table.sibling, NEXT),
        ])
        .await;
        assert_eq!(pair(table, 492).await, [official.id, own.id]);
        belongs(table, &table.sibling, table.seats[0].0).await;
        official.ready(table.store, 0, BUILD).await;
    })
    .await;

    // Nobody waits for a host of neither.
    offer(&[(own, BUILD), (other, BUILD)]).await;
    let two = pair(table, 405).await;
    assert!(two.contains(&own.id) && two.contains(&other.id));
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
    pairs(table, &neutral).await;
}
