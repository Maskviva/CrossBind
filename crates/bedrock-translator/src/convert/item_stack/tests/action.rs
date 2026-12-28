use super::*;
use crate::PacketWrapper;

#[test]
fn variant_mapping_is_invertible_and_skips_the_container_pair() {
    for id in 0..=ACTION_MAX {
        if id == ACTION_PLACE_IN_CONTAINER || id == ACTION_TAKE_OUT_CONTAINER {
            continue;
        }
        assert_eq!(action_id(action_variant(id)), id, "id {id} did not survive");
    }
    assert_eq!(action_variant(6), 6);
    assert_eq!(action_variant(9), 7);
    assert_eq!(action_id(7), 9);
}

pub fn v1001_craft_recipe_auto_default(
    recipe_id: i32,
    num_crafts: u8,
    id: i16,
    count: i32,
) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_count(1);
    w.write_varint(1);
    w.write_count(1);
    w.write_u8(13);
    w.write_varint(recipe_id);
    w.write_u8(num_crafts);
    w.write_u8(1);
    w.write_count(1);
    w.write_u8(INTERNAL_TYPE_DEFAULT);
    w.write_i16_le(id);
    w.write_i16_le(0);
    w.write_varint(count);
    w.write_count(0);
    w.write_i32_le(0);
    w.into_vec()
}

#[test]
fn craft_recipe_auto_refuses_an_unknown_item_name_going_down() {
    let mut w = Writer::new();
    w.write_count(1);
    w.write_varint(1);
    w.write_count(1);
    w.write_uvarint(action_variant(13));
    w.write_u8(13);
    w.write_varint(200);
    w.write_u8(1);
    w.write_count(1);
    w.write_uvarint(RECIPE_DESC_ITEM_NAME.into());
    w.write_u8(RECIPE_DESC_ITEM_NAME);
    Str::write(&mut w, &"modded:widget".to_owned());
    w.write_varint(0);
    w.write_u16_le(1);
    w.write_count(0);
    w.write_i32_le(0);
    let body = w.into_vec();

    let (names, ids) = stone_tables();
    let mut wrapper = PacketWrapper::new(&body);
    assert!(
        !item_stack_request(&mut wrapper, false, &names, &ids).unwrap(),
        "an unknown ingredient name must cancel the request, not fabricate an id"
    );
}

#[test]
fn craft_recipe_auto_sends_complex_alias_as_a_name() {
    let (names, ids) = empty_tables();
    let body = v1001_craft_recipe_auto_complex_alias("minecraft:planks");

    let mut wrapper = PacketWrapper::new(&body);
    assert!(
        item_stack_request(&mut wrapper, true, &names, &ids).unwrap(),
        "an aliased ingredient must not cancel the craft"
    );
    let widened = wrapper.finish();

    let mut r = Reader::new(&widened);
    assert_eq!(r.read_count().unwrap(), 1);
    assert_eq!(r.read_varint().unwrap(), 1);
    assert_eq!(r.read_count().unwrap(), 1);
    assert_eq!(r.read_uvarint().unwrap(), action_variant(13));
    assert_eq!(r.read_u8().unwrap(), 13);
    assert_eq!(r.read_varint().unwrap(), 50);
    assert_eq!(r.read_u8().unwrap(), 1);
    assert_eq!(r.read_count().unwrap(), 1);
    assert_eq!(r.read_uvarint().unwrap(), u32::from(RECIPE_DESC_ITEM_NAME));
    assert_eq!(r.read_u8().unwrap(), RECIPE_DESC_ITEM_NAME);
    assert_eq!(Str::read(&mut r).unwrap(), "minecraft:planks");
    assert_eq!(r.read_varint().unwrap(), 0);
    assert_eq!(r.read_u16_le().unwrap(), 1);
}

pub fn v2168_pull_with_result(name: &str) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_count(1);
    w.write_varint(-3);
    w.write_count(1);
    w.write_uvarint(action_variant(19));
    w.write_u8(19);
    w.write_count(1);
    w.write_uvarint(DESCRIPTOR_DEFAULT);
    w.write_u8(DESCRIPTOR_DEFAULT as u8);
    Str::write(&mut w, &name.to_owned());
    w.write_varint(0);
    w.write_i16_le(64);
    w.write_uvarint(0);
    w.write_count(0);
    w.write_u8(1);
    w.write_count(0);
    w.write_i32_le(0);
    w.into_vec()
}

#[test]
fn v2193_to_v2225_shifts_results_deprecated_variant_and_enum() {
    use crate::item_remap::Hop;

    // Exact 79-byte ItemStackRequest from 2193 client pulling minecraft:sticky_piston
    // Action 0: CraftCreative (variant=12/0x0c, enum=14/0x0e, creative_id=1866)
    // Action 1: ResultsDeprecated (variant=17/0x11, enum=19/0x13 -> 2225: variant=18/0x12, enum=20/0x14)
    let input: Vec<u8> = vec![
        0x01, 0x05, 0x03, 0x0c, 0x0e, 0xca, 0x0e, 0x01, 0x11, 0x13, 0x01, 0x01, 0x01, 0x17, 0x6d,
        0x69, 0x6e, 0x65, 0x63, 0x72, 0x61, 0x66, 0x74, 0x3a, 0x73, 0x74, 0x69, 0x63, 0x6b, 0x79,
        0x5f, 0x70, 0x69, 0x73, 0x74, 0x6f, 0x6e, 0x02, 0x01, 0x00, 0xff, 0xe7, 0xc0, 0xc9, 0x08,
        0x0a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x01, 0x40,
        0x3c, 0x00, 0x32, 0xfd, 0xff, 0xff, 0xff, 0x0c, 0x00, 0x07, 0x00, 0x00, 0x00, 0x00, 0x00,
        0xff, 0xff, 0xff, 0xff,
    ];
    assert_eq!(input.len(), 79);
    let mut expected = input.clone();
    expected[8] = 0x12; // variant shifted 17 -> 18 (after CraftDiscPress inserted at 16)
    expected[9] = 0x14; // ItemStackRequestActionType::CraftResults = 20 in 2225

    let mut state = ConnState::new(2225);
    state.creative.offered.insert(1866);
    let mut w = PacketWrapper::new(&input);
    crate::convert::item_stack::requests(
        &mut w,
        &state,
        Hop {
            from: 2193,
            to: 2225,
            direction: crate::Direction::Serverbound,
        },
    )
    .unwrap();
    let out = w.finish();
    assert_eq!(out, expected);

    // Round-trip 2225 -> 2193 must restore the original 2193 bytes
    let mut w_back = PacketWrapper::new(&out);
    crate::convert::item_stack::requests(
        &mut w_back,
        &state,
        Hop {
            from: 2225,
            to: 2193,
            direction: crate::Direction::Serverbound,
        },
    )
    .unwrap();
    assert_eq!(w_back.finish(), input);
}
