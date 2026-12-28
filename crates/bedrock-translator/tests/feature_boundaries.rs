use bedrock_translator::{packet_ids::ids, Direction, Outcome, Session};

#[test]
fn only_clients_without_the_feature_filter_its_packets() {
    for (id, first) in [
        (ids::CAMERA_SPLINE, 924),
        (ids::SYNC_WORLD_CLOCKS, 944),
        (ids::SET_PLAYER_FURNACE_OPTIONS, 2193),
        (ids::CLIENTBOUND_MATCHMAKING_STATE, 2225),
    ] {
        for client in [859, 860, 898, 924, 944, 975, 2168, 2169, 2193, 2225] {
            let mut session = Session::new(client, 2225).unwrap();
            let cb = session.convert(Direction::Clientbound, id, &[0, 0]);
            assert_eq!(cb.filtered, client < first);
            assert_eq!(cb.outcome == Outcome::Drop, client < first);
            let sb = session.convert(Direction::Serverbound, id, &[0, 0]);
            assert!(!sb.filtered);
        }
    }
}

#[test]
fn invalid_voxel_data_is_not_a_feature_filter() {
    let mut session = Session::new(859, 2225).unwrap();
    for bytes in [&[][..], &[0, 0], &[0, 0, 0]] {
        let result = session.convert(Direction::Clientbound, ids::VOXEL_SHAPES, bytes);
        assert_eq!(result.outcome, Outcome::Drop);
        assert!(!result.filtered);
    }
    let ok = session.convert(Direction::Clientbound, ids::VOXEL_SHAPES, &[0, 0, 0, 0]);
    assert_eq!(ok.outcome, Outcome::Drop);
    assert!(ok.filtered);
}
