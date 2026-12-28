mod common;
use bedrock_protocol::{packet_ids::ids::*, prelude::*};
use bedrock_translator::{Direction::*, Outcome, Session};
use common::send;

fn stack(id: i32) -> Item {
    Item {
        network_id: id,
        count: 7,
        aux_value: 42,
        has_net_id: true,
        stack_net_id: 829,
        user_data: vec![9; 12],
        ..Default::default()
    }
}

fn dirt(id: i32) -> Item {
    Item {
        network_id: id,
        aux_value: 0,
        block_runtime_id: 2186211206u32 as i32,
        user_data: vec![0; 10],
        ..stack(id)
    }
}

fn slot(session: &mut Session, item: &Item) -> Item {
    let mut w = Writer::new();
    w.write_bytes(&[0, 7, 0, 0]);
    ItemInstanceV2168::write(&mut w, item);
    let out = send(session, Clientbound, INVENTORY_SLOT, w.as_slice());
    let mut r = Reader::new(&out);
    assert_eq!(r.read_bytes(5).unwrap(), [0, 7, 0, 0, 0]);
    let converted = ItemInstance::read(&mut r).unwrap();
    assert_eq!(r.remaining(), 0);
    converted
}

#[test]
fn slots_remap_by_name_and_only_clear_unknown_item_data() {
    let mut s = Session::new(859, 2259).unwrap();
    assert_eq!(slot(&mut s, &stack(-1127)), dirt(3));
    assert_eq!(slot(&mut s, &stack(382)), stack(404));
    assert_eq!(slot(&mut s, &Item::default()), Item::default());
    assert_eq!(slot(&mut s, &dirt(3)), dirt(3));
    assert_eq!(
        slot(&mut s, &stack(791)),
        Item {
            network_id: 479,
            block_runtime_id: 0,
            ..dirt(3)
        }
    );
}

#[test]
fn content_including_storage_and_empty_slots_survives_eleven_hops() {
    let mut s = Session::new(859, 2259).unwrap();
    let mut w = Writer::new();
    w.write_bytes(&[0, 3]);
    for item in [stack(-1127), Item::default(), stack(382)] {
        ItemInstanceV2168::write(&mut w, &item);
    }
    w.write_bytes(&[0, 0]);
    ItemInstanceV2168::write(&mut w, &stack(-1127));
    let out = send(&mut s, Clientbound, INVENTORY_CONTENT, w.as_slice());
    let mut r = Reader::new(&out);
    assert_eq!(r.read_bytes(2).unwrap(), [0, 3]);
    for item in [dirt(3), Item::default(), stack(404)] {
        assert_eq!(ItemInstance::read(&mut r).unwrap(), item);
    }
    assert_eq!(r.read_bytes(2).unwrap(), [0, 0]);
    assert_eq!(ItemInstance::read(&mut r).unwrap(), dirt(3));
    assert_eq!(r.remaining(), 0);
}

#[test]
fn player_only_ui_resizes_slots_across_2225_and_drops_extra_slot_updates() {
    let make_content = |count: usize| {
        let mut w = Writer::new();
        w.write_uvarint(124);
        w.write_count(count);
        for _ in 0..count {
            ItemInstanceV2168::write(&mut w, &Item::default());
        }
        w.write_bytes(&[0, 0]);
        ItemInstanceV2168::write(&mut w, &Item::default());
        w.into_vec()
    };

    let mut down = Session::new(2193, 2225).unwrap();
    assert_eq!(
        send(&mut down, Clientbound, INVENTORY_CONTENT, &make_content(57)),
        make_content(54)
    );

    let mut up = Session::new(2225, 2193).unwrap();
    assert_eq!(
        send(&mut up, Clientbound, INVENTORY_CONTENT, &make_content(54)),
        make_content(57)
    );

    let make_slot = |slot_idx: u32| {
        let mut w = Writer::new();
        w.write_uvarint(124);
        w.write_uvarint(slot_idx);
        w.write_bool(false);
        w.write_bool(false);
        ItemInstanceV2168::write(&mut w, &Item::default());
        w.into_vec()
    };

    assert_eq!(
        send(&mut down, Clientbound, INVENTORY_SLOT, &make_slot(53)),
        make_slot(53)
    );
    assert_eq!(
        down.convert(Clientbound, INVENTORY_SLOT, &make_slot(54))
            .outcome,
        Outcome::Drop
    );
}

fn registry(entries: &[(&str, i16)]) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_count(entries.len());
    for &(name, id) in entries {
        w.write_string(name);
        w.write_i16_le(id);
        w.write_bytes(&[0, 0]);
        w.write_bytes(&EMPTY_NAMED_COMPOUND);
    }
    w.into_vec()
}

fn equip(s: &mut Session) -> Item {
    let mut w = Writer::new();
    w.write_uvarint64(88);
    ItemInstanceV2168::write(&mut w, &stack(-1127));
    w.write_bytes(&[4, 4, 0]);
    let out = send(s, Serverbound, PLAYER_EQUIPMENT, w.as_slice());
    let mut r = Reader::new(&out);
    assert_eq!(r.read_uvarint64().unwrap(), 88);
    let item = ItemInstance::read(&mut r).unwrap();
    assert_eq!(r.read_remaining(), [4, 4, 0]);
    item
}

#[test]
fn real_server_tables_are_connection_local_replaceable_and_not_reused_mid_route() {
    let mut a = Session::new(2259, 859).unwrap();
    let mut b = Session::new(2259, 859).unwrap();
    for (s, id) in [(&mut a, 728), (&mut b, 923)] {
        let server = registry(&[("minecraft:dirt", id)]);
        assert_eq!(
            send(s, Clientbound, ITEM_REGISTRY, &server),
            registry(&[("minecraft:dirt", 3)])
        );
    }
    assert_eq!(equip(&mut a), dirt(728));
    assert_eq!(equip(&mut b), dirt(923));
    let invalid = registry(&[("minecraft:dirt", 89), ("minecraft:stone", 89)]);
    assert_eq!(
        a.convert(Clientbound, ITEM_REGISTRY, &invalid).outcome,
        Outcome::Drop
    );
    assert_eq!(equip(&mut a), dirt(728));
    send(
        &mut a,
        Clientbound,
        ITEM_REGISTRY,
        &registry(&[("minecraft:dirt", 12)]),
    );
    assert_eq!(equip(&mut a), dirt(12));
    assert_eq!(equip(&mut b), dirt(923));
}

fn interaction(embedded: bool) -> Vec<u8> {
    let mut w = Writer::new();
    if embedded {
        w.write_bytes(&[0; 32]);
        w.write_count(1);
        w.write_varint(34);
        w.write_bytes(&[1, 0, 0]);
        w.write_bytes(&[0; 8]);
        w.write_uvarint64(22);
        w.write_bytes(&[0; 12]);
        w.write_bool(true);
    }
    w.write_varint(0);
    w.write_bool(false);
    if !embedded {
        w.write_uvarint(2);
    }
    w.write_count(1);
    w.write_bytes(&[0, 1, 0, 0, 2]);
    for id in [-1127, -1127] {
        ItemInstanceV2168::write(&mut w, &stack(id));
    }
    w.write_bytes(&[0, 1]);
    BlockPos::write(&mut w, &(-3, 64, 8));
    w.write_bytes(&[1, 4, 0]);
    ItemInstanceV2168::write(&mut w, &stack(-1127));
    w.write_bytes(&[0; 24]);
    w.write_uvarint(bedrock_protocol::catalog::get(2259).unwrap().blocks["minecraft:stone"]);
    w.write_bytes(&[1, 0]);
    if embedded {
        w.write_bytes(&[0; 4]);
        w.write_bytes(&[0; 28]);
    }
    w.into_vec()
}

#[test]
fn placing_an_unknown_item_rewrites_actions_and_hand_not_the_clicked_stone() {
    for (id, embedded) in [(INVENTORY_TRANSACTION, false), (PLAYER_AUTH_INPUT, true)] {
        let mut s = Session::new(2259, 859).unwrap();
        send(
            &mut s,
            Clientbound,
            ITEM_REGISTRY,
            &registry(&[("minecraft:dirt", 781)]),
        );
        let out = send(&mut s, Serverbound, id, &interaction(embedded));
        let mut r = Reader::new(&out);
        if embedded {
            r.skip(32).unwrap();
            assert_eq!(r.read_uvarint64().unwrap(), 1 << 34);
            r.skip(24).unwrap();
        }
        assert_eq!(r.read_varint().unwrap(), 0);
        if !embedded {
            assert_eq!(r.read_uvarint().unwrap(), 2);
        }
        assert_eq!(r.read_bytes(4).unwrap(), [1, 0, 0, 2]);
        for _ in 0..2 {
            assert_eq!(ItemInstance::read(&mut r).unwrap(), dirt(781));
        }
        assert_eq!(r.read_bytes(2).unwrap(), [0, 1]);
        assert_eq!(NetworkBlockPos::read(&mut r).unwrap(), (-3, 64, 8));
        assert_eq!(r.read_varint().unwrap(), 1);
        assert_eq!(r.read_varint().unwrap(), 2);
        assert_eq!(ItemInstance::read(&mut r).unwrap(), dirt(781));
        r.skip(24).unwrap();
        assert_eq!(
            r.read_uvarint().unwrap(),
            bedrock_protocol::catalog::get(859).unwrap().blocks["minecraft:stone"]
        );
        assert_eq!(r.read_uvarint().unwrap(), 1);
        assert_eq!(r.remaining(), if embedded { 28 } else { 0 });
    }
}

fn result_request(name: &str, runtime: u32, newer: bool) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_count(1);
    w.write_varint(-3);
    w.write_count(1);
    w.write_uvarint(if newer { 18 } else { 17 });
    w.write_u8(if newer { 20 } else { 19 });
    w.write_bytes(&[1, 1, 1]);
    w.write_string(name);
    w.write_varint(0);
    w.write_u16_le(64);
    w.write_uvarint(runtime);
    w.write_count(10);
    w.write_bytes(&[0; 10]);
    w.write_bytes(&[1, 0, 0, 0, 0, 0]);
    w.into_vec()
}

#[test]
fn named_stack_results_use_the_servers_actual_reverse_registry() {
    let mut s = Session::new(2259, 2168).unwrap();
    send(
        &mut s,
        Clientbound,
        ITEM_REGISTRY,
        &registry(&[("minecraft:dirt", 812)]),
    );
    let input = result_request("minecraft:poplar_door", 1550144044, true);
    let expected = result_request("minecraft:dirt", 2186211206, false);
    assert_eq!(
        send(&mut s, Serverbound, ITEM_STACK_REQUEST, &input),
        expected
    );
}

#[test]
fn newer_named_results_with_addons_do_not_alias_a_conflicting_runtime_id() {
    let mut s = Session::new(2259, 2225).unwrap();
    send(
        &mut s,
        Clientbound,
        ITEM_REGISTRY,
        &registry(&[("minecraft:dirt", 812), ("test:ore", -1127)]),
    );
    let input = result_request("minecraft:poplar_door", 1550144044, true);
    let expected = result_request("minecraft:dirt", 2186211206, true);
    assert_eq!(
        send(&mut s, Serverbound, ITEM_STACK_REQUEST, &input),
        expected
    );
    let item = result_request("test:ore", 12345, true);
    assert_eq!(
        send(&mut s, Serverbound, ITEM_STACK_REQUEST, &item),
        result_request("test:ore", 12345, true)
    );
}
