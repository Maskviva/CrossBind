mod common;
use bedrock_protocol::{packet_ids::ids::*, prelude::*};
use bedrock_translator::{Direction::Clientbound, Outcome, Session};
use common::send;

#[test]
fn known_missing_blocks_become_dirt_but_unlisted_states_are_not_guessed() {
    let mut s = Session::new(859, 2259).unwrap();
    for (runtime, expected) in [
        (1550144044, 2186211206),
        (2150698529, 2150698529),
        (314159, 314159),
    ] {
        let mut w = Writer::new();
        BlockPos::write(&mut w, &(12, -48, -31));
        w.write_uvarint(runtime);
        w.write_bytes(&[3, 0]);
        let bytes = send(&mut s, Clientbound, UPDATE_BLOCK, w.as_slice());
        let mut r = Reader::new(&bytes);
        assert_eq!(NetworkBlockPos::read(&mut r).unwrap(), (12, -48, -31));
        assert_eq!(r.read_uvarint().unwrap(), expected);
        assert_eq!(r.read_remaining(), [3, 0]);
    }
}

fn heights(rows: bool) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_bytes(&[0; 14]);
    w.write_count(1);
    w.write_bytes(&[1, 2, 3, 1, 1, 2, 66, 77]);
    for _ in 0..2 {
        w.write_bytes(&[1, 1]);
        for z in 0..16 {
            if rows {
                w.write_uvarint(16);
            }
            w.write_bytes(&[z; 16]);
        }
    }
    w.write_bool(false);
    w.into_vec()
}

#[test]
fn both_subchunk_height_maps_use_rows_starting_with_2193() {
    let mut up = Session::new(2259, 2168).unwrap();
    let mut down = Session::new(2168, 2259).unwrap();
    let mut rows = heights(true);
    assert_eq!(send(&mut up, Clientbound, SUB_CHUNK, &heights(false)), rows);
    assert_eq!(
        send(&mut down, Clientbound, SUB_CHUNK, &rows),
        heights(false)
    );
    rows[25] = 17;
    assert_eq!(
        down.convert(Clientbound, SUB_CHUNK, &rows).outcome,
        Outcome::Drop
    );
}

fn world(protocol: u32, chat: Option<bool>) -> Vec<u8> {
    world_with_checksum(protocol, chat, 0)
}

fn world_with_checksum(protocol: u32, chat: Option<bool>, checksum: i64) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_bytes(&[0; 23]);
    let settings = LevelSettings {
        default_spawn_y: -45,
        day_cycle_stop_time: 12345,
        ..Default::default()
    };
    if protocol >= 2225 {
        LevelSettingsV2225::write(&mut w, &settings);
    } else if protocol >= 2168 {
        LevelSettingsV2168::write(&mut w, &settings);
    } else {
        LevelSettingsV860::write(&mut w, &settings);
    }
    let names = ["server", "world", "scenario", "owner"];
    if protocol < 924 {
        for name in names {
            w.write_string(name);
        }
    }
    if protocol >= 1001 {
        w.write_bytes(&[0; 2]);
    }
    w.write_string("level");
    w.write_string("test");
    w.write_string("");
    w.write_bytes(&[0; 13]);
    w.write_string("");
    w.write_bool(true);
    w.write_string("1.26.40");
    w.write_bytes(&EMPTY_NAMED_COMPOUND);
    w.write_i64_le(checksum);
    w.write_bytes(&[0x57; 16]);
    w.write_bytes(&[1, 1]);
    if protocol < 898 {
        w.write_bool(false);
    }
    w.write_bool(true);
    if protocol >= 924 {
        w.write_bool(true);
        w.write_bytes(&[0; 3]);
        if protocol >= 2259 {
            Optional::<Bool>::write(&mut w, &chat);
        }
        for index in [0, 2, 1, 3] {
            w.write_string(names[index]);
        }
    }
    w.into_vec()
}

#[test]
fn migration_byte_managed_chat_and_world_ids_never_shift_spawn_or_metadata() {
    let mut up = Session::new(2259, 2168).unwrap();
    assert_eq!(
        send(&mut up, Clientbound, START_GAME, &world(2168, None)),
        world(2259, None)
    );
    let mut down = Session::new(2168, 2259).unwrap();
    assert_eq!(
        send(&mut down, Clientbound, START_GAME, &world(2259, Some(true))),
        world(2168, None)
    );
    let mut oldest = Session::new(859, 2259).unwrap();
    assert_eq!(
        send(
            &mut oldest,
            Clientbound,
            START_GAME,
            &world(2259, Some(false))
        ),
        world(859, None)
    );
}

#[test]
fn biome_flag_is_after_the_chunk_payload() {
    let mut up = Session::new(2259, 2168).unwrap();
    let mut down = Session::new(2168, 2259).unwrap();
    let legacy = [0, 0, 0, 4, 0, 0, 0, 3, 4, 5, 6];
    let mut modern = legacy.to_vec();
    modern.push(0);
    assert_eq!(send(&mut up, Clientbound, FULL_CHUNK_DATA, &legacy), modern);
    assert_eq!(
        send(&mut down, Clientbound, FULL_CHUNK_DATA, &modern),
        legacy
    );
    *modern.last_mut().unwrap() = 1;
    assert_eq!(
        down.convert(Clientbound, FULL_CHUNK_DATA, &modern).outcome,
        Outcome::Drop
    );
}

fn dimension_data_packet(
    protocol: u32,
    biome: &str,
    cloud_height: i32,
    render_clouds: bool,
) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_uvarint(1);
    w.write_string("minecraft:overworld");
    if protocol >= 2193 {
        w.write_varint(-64);
        w.write_varint(384);
    } else {
        w.write_varint(320);
        w.write_varint(-64);
    }
    w.write_varint(1);
    w.write_varint(0);
    w.write_bytes(&[0x11; 16]);
    if protocol >= 2193 {
        w.write_string(biome);
    }
    if protocol >= 2225 {
        w.write_varint(cloud_height);
        w.write_bool(render_clouds);
    }
    w.into_vec()
}

#[test]
fn dimension_data_translates_across_2168_2193_and_2225() {
    let mut down_2225_to_2193 = Session::new(2193, 2225).unwrap();
    assert_eq!(
        send(
            &mut down_2225_to_2193,
            Clientbound,
            DIMENSION_DATA,
            &dimension_data_packet(2225, "minecraft:plains", 192, false),
        ),
        dimension_data_packet(2193, "minecraft:plains", 0, false),
    );

    let mut up_2193_to_2225 = Session::new(2225, 2193).unwrap();
    assert_eq!(
        send(
            &mut up_2193_to_2225,
            Clientbound,
            DIMENSION_DATA,
            &dimension_data_packet(2193, "minecraft:plains", 0, false),
        ),
        dimension_data_packet(2225, "minecraft:plains", 128, true),
    );

    let mut down_2225_to_2168 = Session::new(2168, 2225).unwrap();
    assert_eq!(
        send(
            &mut down_2225_to_2168,
            Clientbound,
            DIMENSION_DATA,
            &dimension_data_packet(2225, "minecraft:plains", 192, false),
        ),
        dimension_data_packet(2168, "", 0, false),
    );

    let mut up_2168_to_2225 = Session::new(2225, 2168).unwrap();
    assert_eq!(
        send(
            &mut up_2168_to_2225,
            Clientbound,
            DIMENSION_DATA,
            &dimension_data_packet(2168, "", 0, false),
        ),
        dimension_data_packet(2225, "", 128, true),
    );
}

#[test]
fn checksum_does_not_cross_a_changed_palette_or_overwrite_the_template_uuid() {
    for (from, to) in [
        (2193, 2225),
        (2225, 2193),
        (2225, 2259),
        (2259, 2225),
        (2259, 2193),
    ] {
        let mut s = Session::new(to, from).unwrap();
        let input = world_with_checksum(from, None, 0x1234_5678_7654_3210);
        assert_eq!(
            send(&mut s, Clientbound, START_GAME, &input),
            world(to, None)
        );
        let mut same = Session::new(from, from).unwrap();
        assert_eq!(
            same.convert(Clientbound, START_GAME, &input).outcome,
            Outcome::Unchanged
        );
    }
}
