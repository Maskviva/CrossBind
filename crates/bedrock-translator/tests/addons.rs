mod common;
use bedrock_protocol::{catalog, packet_ids::ids::*, prelude::*};
use bedrock_translator::{Direction::*, Outcome, Session};
use common::send;
use std::collections::{HashMap, HashSet};

const COMPONENT: &[u8] = &[10, 0, 8, 1, b'k', 3, b'a', b'b', b'c', 0];
const TOOL: &str = "test:axe";
const APPLE: &str = "minecraft:apple";

fn registry(entries: &[(&str, i16)]) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_count(entries.len());
    for &(name, id) in entries {
        w.write_string(name);
        w.write_i16_le(id);
        w.write_bool(name == TOOL);
        w.write_varint(i32::from(name == TOOL));
        w.write_bytes(if name == TOOL {
            COMPONENT
        } else {
            &EMPTY_NAMED_COMPOUND
        });
    }
    w.into_vec()
}

fn install(s: &mut Session, entries: &[(&str, i16)]) -> HashMap<String, i32> {
    let out = send(s, Clientbound, ITEM_REGISTRY, &registry(entries));
    let mut r = Reader::new(&out);
    let mut names = HashMap::new();
    let mut ids = HashSet::new();
    for _ in 0..r.read_count().unwrap() {
        let name = r.read_string().unwrap();
        let id = i32::from(r.read_i16_le().unwrap());
        assert!(id != 0 && ids.insert(id));
        assert_eq!(r.read_bool().unwrap(), name == TOOL);
        assert_eq!(r.read_varint().unwrap(), i32::from(name == TOOL));
        let tag = NamedCompoundTag::read(&mut r).unwrap();
        if name == TOOL {
            assert_eq!(tag, COMPONENT);
        } else {
            assert_eq!(tag, EMPTY_NAMED_COMPOUND);
        }
        assert!(names.insert(name.to_owned(), id).is_none());
    }
    assert_eq!(r.remaining(), 0);
    names
}

fn stack(id: i32) -> Item {
    Item {
        network_id: id,
        count: 2,
        aux_value: 8,
        user_data: vec![7; 12],
        ..Default::default()
    }
}

fn slot(s: &mut Session, id: i32) -> Item {
    let mut w = Writer::new();
    w.write_bytes(&[0, 5, 0, 0]);
    ItemInstanceV2168::write(&mut w, &stack(id));
    let out = send(s, Clientbound, INVENTORY_SLOT, w.as_slice());
    let mut r = Reader::new(&out);
    assert_eq!(r.read_bytes(4).unwrap(), [0, 5, 0, 0]);
    let item = ItemInstanceV2168::read(&mut r).unwrap();
    assert_eq!(r.remaining(), 0);
    item
}

fn equip(s: &mut Session, id: i32) -> Item {
    let mut w = Writer::new();
    w.write_uvarint64(24);
    ItemInstanceV2168::write(&mut w, &stack(id));
    w.write_bytes(&[1, 1, 0]);
    let out = send(s, Serverbound, PLAYER_EQUIPMENT, w.as_slice());
    let mut r = Reader::new(&out);
    assert_eq!(r.read_uvarint64().unwrap(), 24);
    let item = ItemInstanceV2168::read(&mut r).unwrap();
    assert_eq!(r.read_remaining(), [1, 1, 0]);
    item
}

#[test]
fn projected_catalog_preserves_components_block_items_and_eggs_across_hops() {
    for client in [2168, 2193, 2259] {
        let mut s = Session::new(client, 2225).unwrap();
        let conflict = catalog::get(client).unwrap().items.id(APPLE).unwrap() as i16;
        let rows = [
            (APPLE, 1001),
            (TOOL, conflict),
            ("test:ore", -2345),
            ("test:moth_spawn_egg", 1002),
            ("minecraft:dirt", 3),
        ];
        let ids = install(&mut s, &rows);
        assert_eq!(ids.len(), rows.len());
        assert_eq!(ids[TOOL], i32::from(conflict));
        assert_eq!(ids["test:ore"], -2345);
        for (key, original) in rows {
            assert_eq!(slot(&mut s, original.into()), stack(ids[key]));
            assert_eq!(equip(&mut s, ids[key]), stack(original.into()));
        }
    }
}

#[test]
fn malformed_refresh_never_changes_live_tables_and_replacement_is_connection_local() {
    let mut a = Session::new(2168, 2225).unwrap();
    let mut b = Session::new(2168, 2225).unwrap();
    let old = install(&mut a, &[(TOOL, 878), (APPLE, 1001), ("minecraft:dirt", 3)]);
    let other = install(&mut b, &[(APPLE, 1004), ("minecraft:dirt", 3)]);
    assert_ne!(old[APPLE], other[APPLE]);
    let mut trailing = registry(&[(TOOL, 12)]);
    trailing.push(1);
    for packet in [
        registry(&[(TOOL, 1), (TOOL, 2)]),
        registry(&[(APPLE, 2), (TOOL, 2)]),
        registry(&[(TOOL, 0)]),
        registry(&[("minecraft:made_up", 9)]),
        vec![1, 7, 0],
        trailing,
    ] {
        assert_eq!(
            a.convert(Clientbound, ITEM_REGISTRY, &packet).outcome,
            Outcome::Drop
        );
        assert_eq!(equip(&mut a, old[APPLE]), stack(1001));
        assert_eq!(slot(&mut a, 878), stack(878));
    }
    install(&mut a, &[(APPLE, 1008), ("minecraft:dirt", 3)]);
    assert_eq!(equip(&mut a, other[APPLE]), stack(1008));
    assert_eq!(equip(&mut b, other[APPLE]), stack(1004));
    assert_eq!(slot(&mut a, 878).network_id, 3);
}

#[test]
fn addons_never_enable_missing_vanilla_items_or_unregistered_client_ids() {
    let mut old = Session::new(2193, 2225).unwrap();
    let ids = install(
        &mut old,
        &[
            (TOOL, 853),
            ("minecraft:dirt", 3),
            ("minecraft:ice_crystal", -1248),
        ],
    );
    assert!(!ids.contains_key("minecraft:ice_crystal"));
    let fallback = slot(&mut old, -1248);
    assert_eq!(fallback.network_id, 3);
    assert_eq!(fallback.user_data, vec![0; 10]);
    let mut new = Session::new(2259, 2225).unwrap();
    install(&mut new, &[(TOOL, 853), ("minecraft:dirt", 999)]);
    assert_eq!(equip(&mut new, 853), stack(853));
    assert_eq!(equip(&mut new, 31234).network_id, 999);
}

#[test]
fn conflicting_vanilla_ids_are_allocated_without_claiming_other_vanilla_slots() {
    let mut s = Session::new(2193, 2225).unwrap();
    let ids = install(
        &mut s,
        &[
            (TOOL, 882),
            (APPLE, 853),
            ("test:extra", 884),
            ("minecraft:dirt", 3),
        ],
    );
    assert_eq!(ids[APPLE], 885);
    assert_eq!(equip(&mut s, 885), stack(853));
    assert_eq!(slot(&mut s, 853), stack(885));
}
