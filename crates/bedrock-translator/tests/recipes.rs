mod common;
use bedrock_protocol::{packet_ids::ids::*, prelude::*};
use bedrock_translator::{Direction::Clientbound, Session};
use common::send;

fn modern_recipe(output: i32) -> Vec<u8> {
    with_ingredient("minecraft:acacia_boat", output, 382)
}

fn with_ingredient(name: &str, output: i32, brew: i32) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_count(0);
    w.write_count(1);
    w.write_string("test:boat");
    w.write_count(1);
    w.write_uvarint(1);
    w.write_string("name");
    w.write_string(name);
    w.write_varint(0);
    w.write_varint(1);
    w.write_count(1);
    NetworkItemInstanceDescriptorV2168::write(
        &mut w,
        &Item {
            network_id: output,
            count: 1,
            user_data: vec![0; 10],
            ..Default::default()
        },
    );
    w.write_bytes(&[0; 16]);
    w.write_string("crafting_table");
    w.write_bytes(&[0, 1, 2, 0, 31]);
    w.write_bytes(&[0; 6]);
    w.write_count(1);
    for n in [brew, 1, brew, 2, brew, 3] {
        w.write_varint(n);
    }
    w.write_bytes(&[0, 0, 1]);
    w.into_vec()
}

#[test]
fn output_ingredients_and_brewing_are_in_the_final_clients_namespace() {
    let mut s = Session::new(859, 2259).unwrap();
    for (id, expected) in [(382, 404), (-1127, 3)] {
        let out = send(&mut s, Clientbound, CRAFTING_DATA, &modern_recipe(id));
        let mut r = Reader::new(&out);
        assert_eq!(r.read_bytes(2).unwrap(), [1, 0]);
        assert_eq!(r.read_string().unwrap(), "test:boat");
        assert_eq!(r.read_bytes(2).unwrap(), [1, 1]);
        assert_eq!(r.read_i16_le().unwrap(), 404);
        assert_eq!(r.read_bytes(4).unwrap(), [0, 0, 2, 1]);
        let result = NetworkItemInstanceDescriptor::read(&mut r).unwrap();
        assert_eq!(result.network_id, expected);
        if expected == 3 {
            assert_eq!(result.block_runtime_id as u32, 2186211206);
        }
        r.skip(16).unwrap();
        assert_eq!(r.read_string().unwrap(), "crafting_table");
        assert_eq!(r.read_bytes(4).unwrap(), [0, 1, 31, 1]);
        for n in [404, 1, 404, 2, 404, 3] {
            assert_eq!(r.read_varint().unwrap(), n);
        }
        assert_eq!(r.read_remaining(), [0, 0, 1]);
    }
}

#[test]
fn addon_ingredients_outputs_and_brewing_follow_the_same_projected_catalog() {
    let mut s = Session::new(2168, 2225).unwrap();
    let mut w = Writer::new();
    w.write_count(3);
    for (name, id) in [
        ("minecraft:acacia_boat", 853),
        ("test:boat", 382),
        ("minecraft:dirt", 3),
    ] {
        w.write_string(name);
        w.write_i16_le(id);
        w.write_bytes(&[0, 0]);
        w.write_bytes(&EMPTY_NAMED_COMPOUND);
    }
    let table = send(&mut s, Clientbound, ITEM_REGISTRY, w.as_slice());
    let mut r = Reader::new(&table);
    assert_eq!(r.read_count().unwrap(), 3);
    assert_eq!(r.read_string().unwrap(), "minecraft:acacia_boat");
    let boat = i32::from(r.read_i16_le().unwrap());
    assert_ne!(boat, 382);
    assert_ne!(boat, 853);
    for (name, original, mapped) in [
        ("test:boat", 382, 382),
        ("minecraft:acacia_boat", 853, boat),
    ] {
        let input = with_ingredient(name, original, original);
        let expected = with_ingredient(name, mapped, mapped);
        assert_eq!(send(&mut s, Clientbound, CRAFTING_DATA, &input), expected);
    }
}
