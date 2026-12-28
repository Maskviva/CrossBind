mod common;
use bedrock_protocol::packet_ids::ids::*;
use bedrock_translator::{
    live_registry, steps, translate, ConnState, Direction::*, Outcome, Registry, Session,
    Translator, VersionError,
};
use common::send;
use std::sync::Arc;

#[test]
fn both_orientations_cross_every_boundary() {
    let all = [
        859, 860, 898, 924, 944, 975, 1001, 2168, 2169, 2193, 2225, 2259,
    ];
    let mut old = Session::new("1.21.120", "1.26.70.3").unwrap();
    let new = Session::new("2259", 859).unwrap();
    assert_eq!(old.route(Serverbound), all);
    assert_eq!(new.route(Clientbound), all);
    let mut reverse = all;
    reverse.reverse();
    assert_eq!(old.route(Clientbound), reverse);
    assert_eq!(new.route(Serverbound), reverse);
    let mut login = 859u32.to_be_bytes().to_vec();
    login.extend([8, 9, 7, 3]);
    let rewritten = send(&mut old, Serverbound, LOGIN, &login);
    assert_eq!(&rewritten[..4], &2259u32.to_be_bytes());
    assert_eq!(&rewritten[4..], &login[4..]);
    assert_eq!(
        old.convert(Serverbound, LOGIN, &rewritten).outcome,
        Outcome::Drop
    );
}

#[test]
fn unknown_missing_and_native_versions_are_distinct() {
    assert!(matches!(
        Session::new("1.26.70.99", 859),
        Err(VersionError::Unknown(_))
    ));
    assert!(matches!(
        Session::new(844, 859),
        Err(VersionError::NoPath {
            client: 844,
            server: 859
        })
    ));
    let mut native = Session::new("1.26.32", 1001).unwrap();
    assert_eq!(native.route(Clientbound), [1001]);
    assert_eq!(
        native.convert(Clientbound, INVENTORY_SLOT, &[0xff]).outcome,
        Outcome::Unchanged
    );
    let mut edges = steps::all();
    edges.retain(|s| (s.server_protocol, s.client_protocol) != (860, 898));
    edges.push(Arc::new(Translator::new("shortcut", 859, 2259)));
    let broken = Registry::build(859, vec![], edges);
    assert!(broken.chain(860).is_some());
    assert!(broken.chain(2259).is_none());
}

#[test]
fn untested_live_routes_require_opt_in() {
    let restricted = live_registry(2168, false);
    assert!(restricted.chain(2169).is_some());
    assert!(restricted.chain(2193).is_none());
    let mut state = ConnState::new(2168);
    let client = 2259u32.to_be_bytes();
    let r = translate(
        &restricted,
        &mut state,
        Serverbound,
        REQUEST_NETWORK_SETTINGS,
        &client,
    );
    assert_eq!(r.outcome, Outcome::Unchanged);
    assert_eq!(
        translate(
            &restricted,
            &mut state,
            Serverbound,
            LOGIN,
            &859u32.to_be_bytes()
        )
        .outcome,
        Outcome::Drop
    );
    let enabled = live_registry(2168, true);
    assert_eq!(
        translate(
            &enabled,
            &mut ConnState::new(2168),
            Serverbound,
            REQUEST_NETWORK_SETTINGS,
            &client
        )
        .outcome,
        Outcome::Rewritten(2168u32.to_be_bytes().to_vec())
    );
}
