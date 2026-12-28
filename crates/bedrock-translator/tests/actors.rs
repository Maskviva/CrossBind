mod common;
use bedrock_protocol::{packet_ids::ids::*, prelude::*};
use bedrock_translator::{Direction::*, Outcome, Session};
use common::send;

fn actor(name: &str, modern: bool) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_varint64(-189);
    w.write_uvarint64(572);
    w.write_string(name);
    w.write_bytes(&[0; 45]);
    if modern {
        w.write_bool(false);
    }
    w.into_vec()
}

#[test]
fn replacing_a_mob_keeps_both_instance_ids_and_never_reverses_the_substitution() {
    let mut s = Session::new(859, 2259).unwrap();
    let down = send(
        &mut s,
        Clientbound,
        ADD_ACTOR,
        &actor("minecraft:frostbite", true),
    );
    assert_eq!(down, actor("minecraft:bat", false));
    assert_eq!(
        send(
            &mut s,
            Clientbound,
            ADD_ACTOR,
            &actor("minecraft:pig", true)
        ),
        actor("minecraft:pig", false)
    );
    let mut reverse = Session::new(2259, 859).unwrap();
    assert_eq!(
        send(&mut reverse, Clientbound, ADD_ACTOR, &down),
        actor("minecraft:bat", true)
    );
}

fn list(ids: &[&str]) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_bytes(&[10, 0, 9]);
    w.write_string("idlist");
    w.write_u8(10);
    w.write_varint(ids.len() as i32);
    for name in ids {
        w.write_u8(8);
        w.write_string("id");
        w.write_string(name);
        w.write_u8(3);
        w.write_string("rid");
        w.write_varint(19);
        w.write_u8(0);
    }
    w.write_bytes(&[1, 1, b'x', 7, 0]);
    w.into_vec()
}

#[test]
fn registry_filters_unknown_entities_without_touching_other_nbt() {
    let mut s = Session::new(859, 2259).unwrap();
    let packet = list(&["minecraft:bat", "minecraft:frostbite", "minecraft:pig"]);
    let expected = list(&["minecraft:bat", "minecraft:pig"]);
    assert_eq!(
        send(&mut s, Clientbound, AVAILABLE_ACTOR_ID_LIST, &packet),
        expected
    );
    for n in 0..packet.len() {
        assert!(ActorIdentifiers::read(&packet[..n]).is_err());
    }
    let invalid = list(&["minecraft:bat", "minecraft:bat"]);
    assert_eq!(
        s.convert(Clientbound, AVAILABLE_ACTOR_ID_LIST, &invalid)
            .outcome,
        Outcome::Drop
    );
}

fn creative(entries: &[(u32, i32)], modern: bool) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_count(0);
    w.write_count(entries.len());
    for &(index, id) in entries {
        w.write_uvarint(index);
        let item = Item {
            network_id: id,
            count: 1,
            user_data: vec![0; 10],
            ..Default::default()
        };
        if modern {
            NetworkItemInstanceDescriptorV2168::write(&mut w, &item);
        } else {
            NetworkItemInstanceDescriptor::write(&mut w, &item);
        }
        w.write_uvarint(0);
    }
    w.into_vec()
}

fn pull(index: u32, modern: bool) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_count(1);
    w.write_varint(-9);
    w.write_count(1);
    if modern {
        w.write_uvarint(12);
    }
    w.write_u8(14);
    w.write_uvarint(index);
    w.write_u8(1);
    w.write_count(0);
    w.write_i32_le(0);
    w.into_vec()
}

#[test]
fn creative_fallback_uses_actual_server_indices_and_resets_on_refresh() {
    let mut s = Session::new(859, 2259).unwrap();
    assert_eq!(
        s.convert(Serverbound, ITEM_STACK_REQUEST, &pull(7, false))
            .outcome,
        Outcome::Drop
    );
    let entries = [(811, 3), (899, 457), (12, -1127), (93, 791), (24, 382)];
    send(
        &mut s,
        Clientbound,
        CREATIVE_CONTENT,
        &creative(&entries, true),
    );
    for (requested, delivered) in [(12, 811), (93, 899), (24, 24), (739, 811)] {
        let converted = send(
            &mut s,
            Serverbound,
            ITEM_STACK_REQUEST,
            &pull(requested, false),
        );
        assert_eq!(converted, pull(delivered, true));
    }
    send(
        &mut s,
        Clientbound,
        CREATIVE_CONTENT,
        &creative(&[(4, 3)], true),
    );
    assert_eq!(
        send(&mut s, Serverbound, ITEM_STACK_REQUEST, &pull(93, false)),
        pull(4, true)
    );
}

#[test]
fn new_client_cannot_use_an_unknown_creative_index_on_old_server() {
    let mut s = Session::new(2259, 859).unwrap();
    send(
        &mut s,
        Clientbound,
        CREATIVE_CONTENT,
        &creative(&[(55, 3), (61, 404)], false),
    );
    assert_eq!(
        send(&mut s, Serverbound, ITEM_STACK_REQUEST, &pull(9122, true)),
        pull(55, false)
    );
    assert_eq!(
        send(&mut s, Serverbound, ITEM_STACK_REQUEST, &pull(61, true)),
        pull(61, false)
    );
}

#[test]
fn custom_actors_need_a_valid_registration_on_the_same_connection() {
    let mut s = Session::new(2168, 2225).unwrap();
    let mut other = Session::new(2168, 2225).unwrap();
    let custom = actor("test:moth", true);
    let bat = actor("minecraft:bat", false);
    assert_eq!(send(&mut s, Clientbound, ADD_ACTOR, &custom), bat);
    let packet = list(&["minecraft:bat", "test:moth", "minecraft:frostbite"]);
    assert_eq!(
        send(&mut s, Clientbound, AVAILABLE_ACTOR_ID_LIST, &packet),
        list(&["minecraft:bat", "test:moth"])
    );
    assert_eq!(
        send(&mut s, Clientbound, ADD_ACTOR, &custom),
        actor("test:moth", false)
    );
    assert_eq!(send(&mut other, Clientbound, ADD_ACTOR, &custom), bat);
    assert_eq!(
        send(&mut s, Clientbound, ADD_ACTOR, &actor("test:unknown", true)),
        bat
    );
    assert_eq!(
        s.convert(
            Clientbound,
            AVAILABLE_ACTOR_ID_LIST,
            &list(&["test:ant", "test:ant"])
        )
        .outcome,
        Outcome::Drop
    );
    assert_eq!(
        send(&mut s, Clientbound, ADD_ACTOR, &custom),
        actor("test:moth", false)
    );
    send(
        &mut s,
        Clientbound,
        AVAILABLE_ACTOR_ID_LIST,
        &list(&["minecraft:bat"]),
    );
    assert_eq!(send(&mut s, Clientbound, ADD_ACTOR, &custom), bat);
}
