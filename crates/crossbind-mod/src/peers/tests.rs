use super::*;
use bedrock_translator::{build_registry, registry_through};

#[test]
fn native_neighbors_keep_independent_directions_and_settings() {
    let routes = build_registry(2225);
    let peers = Peers::new(2225, 2225);
    for (conn, client) in [(1, 2193), (2, 2259), (3, 2168), (4, 2169)] {
        let peer = peers.get(conn);
        let mut peer = peer.lock().unwrap();
        assert_eq!(
            peer.negotiate(&routes, ids::REQUEST_NETWORK_SETTINGS, client),
            Some(2225)
        );
        let original = [0, 1, 1, 0, 1, 42, 0, 0, 128, 63];
        let reply = translate(
            &routes,
            &mut peer.state,
            Direction::Clientbound,
            ids::NETWORK_SETTINGS,
            &original,
        );
        if client == 2259 {
            let mut expected = original.to_vec();
            expected.push(0);
            assert_eq!(reply.outcome, Outcome::Rewritten(expected));
        } else {
            assert_eq!(reply.outcome, Outcome::Unchanged);
        }
        assert!(peer
            .observe(ids::NETWORK_SETTINGS, &original, &reply.outcome)
            .is_none());
    }
    for (conn, client) in [(2, 2259), (1, 2193), (3, 2168), (4, 2169)] {
        let peer = peers.get(conn);
        let mut peer = peer.lock().unwrap();
        assert_eq!(peer.negotiate(&routes, ids::LOGIN, client), Some(2225));
        assert_eq!(peer.negotiate(&routes, ids::LOGIN, client), None);
        assert_eq!(peer.state.client_protocol, client);
        assert!(peer
            .observe(ids::START_GAME, &[], &Outcome::Rewritten(vec![1]))
            .is_some());
        assert!(peer
            .observe(ids::START_GAME, &[], &Outcome::Rewritten(vec![1]))
            .is_none());
    }
    peers.clear(1);
    assert!(!peers.get(1).lock().unwrap().state.is_identified());
    assert_eq!(peers.get(2).lock().unwrap().state.client_protocol, 2259);
}

#[test]
fn native_unsupported_and_disabled_routes_leave_no_translation_state() {
    let all = build_registry(2225);
    let restricted = registry_through(2225, 2169);
    let peers = Peers::new(2225, 2225);
    let peer = peers.get(7);
    let mut peer = peer.lock().unwrap();
    for client in [0, 2225, 2260, 9999] {
        assert_eq!(
            peer.negotiate(&all, ids::REQUEST_NETWORK_SETTINGS, client),
            None
        );
        assert_eq!(peer.negotiate(&all, ids::LOGIN, client), None);
    }
    for client in [2193, 2259] {
        assert_eq!(
            peer.negotiate(&restricted, ids::REQUEST_NETWORK_SETTINGS, client),
            None
        );
        assert_eq!(peer.negotiate(&all, ids::LOGIN, client), None);
    }
    assert!(!peer.state.is_identified());
}

#[test]
fn login_requires_matching_request_and_network_settings() {
    let routes = build_registry(2225);
    let peers = Peers::new(2225, 2225);
    let peer = peers.get(3);
    let mut peer = peer.lock().unwrap();
    assert_eq!(
        peer.negotiate(&routes, ids::REQUEST_NETWORK_SETTINGS, 2259),
        Some(2225)
    );
    assert_eq!(peer.negotiate(&routes, ids::LOGIN, 2259), None);
    assert_eq!(
        peer.negotiate(&routes, ids::REQUEST_NETWORK_SETTINGS, 2193),
        None
    );
    assert!(peer
        .observe(ids::NETWORK_SETTINGS, &[0; 10], &Outcome::Drop)
        .is_some());
    assert_eq!(peer.negotiate(&routes, ids::LOGIN, 2259), None);
    assert!(peer
        .observe(
            ids::NETWORK_SETTINGS,
            &[0; 10],
            &Outcome::Rewritten(vec![0; 11])
        )
        .is_none());
    assert_eq!(peer.negotiate(&routes, ids::LOGIN, 2193), None);
    assert_eq!(peer.negotiate(&routes, ids::LOGIN, 2225), None);
    assert_eq!(peer.negotiate(&routes, ids::LOGIN, 2259), Some(2225));
}

#[test]
fn failures_log_codes_not_payloads() {
    let peers = Peers::new(2225, 2225);
    let peer = peers.get(2);
    let mut peer = peer.lock().unwrap();
    for code in [1i32, 2] {
        let log = peer
            .observe(ids::PLAY_STATUS, &code.to_be_bytes(), &Outcome::Unchanged)
            .unwrap();
        assert!(log.contains(&format!("PlayStatus={code}")));
    }
    assert!(peer
        .observe(ids::PLAY_STATUS, &[0, 0], &Outcome::Unchanged)
        .is_none());
    peer.negotiate(&build_registry(2225), ids::REQUEST_NETWORK_SETTINGS, 2193);
    let text = peer
        .observe(ids::DISCONNECT, b"\x68\x00private", &Outcome::Unchanged)
        .unwrap();
    assert!(text.contains("reason=52"));
    assert!(!text.contains("private"));
}

#[test]
fn inventory_deltas_are_filtered_only_in_the_negotiated_pre_world_window() {
    let routes = build_registry(2225);
    let peers = Peers::new(2225, 2225);
    let conn = peers.get(6);
    let mut peer = conn.lock().unwrap();
    let dir = Direction::Clientbound;
    let data = [0; 12];
    assert_eq!(
        peer.packet(&routes, dir, ids::INVENTORY_SLOT, &data)
            .outcome,
        Outcome::Unchanged
    );
    assert_eq!(
        peer.negotiate(&routes, ids::REQUEST_NETWORK_SETTINGS, 2193),
        Some(2225)
    );
    peer.observe(ids::NETWORK_SETTINGS, &[0; 10], &Outcome::Unchanged);
    assert_eq!(peer.negotiate(&routes, ids::LOGIN, 2193), Some(2225));
    peer.observe(ids::RESOURCE_PACK_STACK, &[], &Outcome::Unchanged);
    for id in [ids::INVENTORY_SLOT, ids::INVENTORY_TRANSACTION] {
        let result = peer.packet(&routes, dir, id, &data);
        assert!(result.filtered);
        assert_eq!(result.outcome, Outcome::Drop);
    }
    assert!(peer
        .observe(ids::START_GAME, &[], &Outcome::Rewritten(vec![1]))
        .unwrap()
        .contains("filtered=2"));
    assert!(
        !peer
            .packet(&routes, dir, ids::INVENTORY_SLOT, &data)
            .filtered
    );
    assert!(peer
        .observe(ids::ITEM_REGISTRY, &[], &Outcome::Drop)
        .is_none());
    assert!(peer
        .observe(ids::ITEM_REGISTRY, &[], &Outcome::Rewritten(vec![1]))
        .is_some());
    assert!(peer.phase == Phase::World);
    for id in [ids::REQUEST_CHUNK_RADIUS, ids::SET_LOCAL_PLAYER_AS_INIT] {
        for first in [true, false] {
            let r = peer.packet(&routes, Direction::Serverbound, id, &[1]);
            assert_eq!(r.notices.iter().any(|n| n.contains("received")), first);
        }
    }
    assert!(peer.phase == Phase::Playing);
}
