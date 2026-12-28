use crate::{ConnState, PacketWrapper};
use bedrock_protocol::prelude::*;

/// Protocol 2169 (1.26.45) knows vanilla biomes 0..=194; `dappled_forest` (195)
/// was introduced in 1.26.50 (protocol 2193). Sending an unknown biome in
/// `BiomeDefinitionListPacket` causes Bedrock clients to hard-disconnect with
/// `InitialConnection-90` (`BadPacket`) shortly after spawn.
const FIRST_V2193_BIOME_ID: i16 = 195;

pub(super) fn biome_definition_list(
    w: &mut PacketWrapper,
    state: &mut ConnState,
    newer: bool,
) -> Result<()> {
    if newer {
        w.passthrough_all();
        return Ok(());
    }

    let r = w.reader();
    let count = r.read_count()?;
    let mut entries = Vec::with_capacity(count);

    for _ in 0..count {
        let start = r.position();
        let name_index = r.read_i16_le()?;
        let biome_id = r.read_i16_le()?;
        // temperature, downfall, foliage_snow, depth, scale (5x f32) + map_water_color (i32) + rain (bool)
        r.skip(5 * 4 + 4 + 1)?;
        if r.read_bool()? {
            let tags = r.read_count()?;
            r.skip(tags * 2)?;
        }
        if r.read_bool()? {
            return Err(Error::Invalid(
                "BiomeDefinitionList carries ChunkGeneration which is unsupported for 2193->2169 filtering",
            ));
        }
        let end = r.position();
        entries.push((name_index, biome_id, start, end));
    }

    let string_table_start = r.position();
    let str_count = r.read_count()?;
    let mut strings = Vec::with_capacity(str_count);
    for _ in 0..str_count {
        strings.push(r.read_string()?);
    }
    if r.remaining() != 0 {
        return Err(Error::Invalid("trailing BiomeDefinitionList bytes"));
    }

    let full = r.bytes_from(0).to_vec();
    let kept: Vec<(usize, usize)> = entries
        .iter()
        .filter_map(|&(name_index, biome_id, start, end)| {
            let name = usize::try_from(name_index)
                .ok()
                .and_then(|idx| strings.get(idx))
                .map(String::as_str);
            let is_v2193_biome = biome_id >= FIRST_V2193_BIOME_ID
                || matches!(name, Some("dappled_forest" | "minecraft:dappled_forest"));
            if is_v2193_biome {
                None
            } else {
                Some((start, end))
            }
        })
        .collect();

    if crate::diag::enabled() {
        state.notices.push(format!(
            "biome registry 2193 -> 2169: {} -> {} (dropped {})",
            entries.len(),
            kept.len(),
            entries.len() - kept.len()
        ));
    }

    w.writer().write_count(kept.len());
    for (start, end) in kept {
        w.writer().write_bytes(&full[start..end]);
    }
    w.writer().write_bytes(&full[string_table_start..]);
    Ok(())
}

/// Protocol 2193 (1.26.50) removed the top-level `Player ID` (`ActorUniqueID`,
/// `varint64`) field from `BossEventPacket` (ID 74), leaving:
/// `Target Actor ID (varint64)`, `Event Type (u8)`, `Name`, `Filtered Name`,
/// `Health Percentage`, `Color`, `Overlay`.
pub(super) fn boss_event(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    w.passthrough::<VarInt64>()?;
    if newer {
        w.read::<VarInt64>()?;
    } else {
        w.write::<VarInt64>(0);
    }
    w.passthrough_all();
    Ok(())
}

/// Protocol 2193 (1.26.50) inserted `Bypass Listener Range Check` (`bool`)
/// before `Server Sound Handle` (`Optional<u64>`) and appended
/// `Playback Position Seconds` (`Optional<f32>`) and `Start Delay Seconds`
/// (`Optional<f32>`) to `PlaySoundPacket` (ID 86).
pub(super) fn play_sound(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    w.passthrough::<Str>()?;
    w.passthrough::<BlockPos>()?;
    w.passthrough::<FloatLe>()?;
    w.passthrough::<FloatLe>()?;
    w.passthrough::<VarInt>()?;
    if newer {
        w.write::<Bool>(false);
    } else {
        w.read::<Bool>()?;
    }
    w.passthrough::<Optional<UInt64Le>>()?;
    if newer {
        w.write::<Optional<FloatLe>>(None);
        w.write::<Optional<FloatLe>>(None);
    } else {
        w.read::<Optional<FloatLe>>()?;
        w.read::<Optional<FloatLe>>()?;
    }
    if w.has_remaining() {
        return Err(Error::Invalid("trailing PlaySound bytes"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_biome_packet(biomes: &[(i16, i16, &[u16])], strings: &[&str]) -> Vec<u8> {
        let mut w = Writer::new();
        w.write_count(biomes.len());
        for &(name_index, biome_id, tags) in biomes {
            w.write_i16_le(name_index);
            w.write_i16_le(biome_id);
            for _ in 0..5 {
                w.write_f32_le(0.5);
            }
            w.write_i32_le(0x0044_AFF5);
            w.write_bool(true);
            w.write_bool(!tags.is_empty());
            if !tags.is_empty() {
                w.write_count(tags.len());
                for &t in tags {
                    w.write_u16_le(t);
                }
            }
            w.write_bool(false);
        }
        w.write_count(strings.len());
        for s in strings {
            w.write_string(s);
        }
        w.into_vec()
    }

    #[test]
    fn strips_dappled_forest_biome_toward_v2169_and_preserves_string_table() {
        let strings = ["plains", "dappled_forest", "forest", "overworld"];
        let v2193 = build_biome_packet(&[(0, 1, &[3]), (1, 195, &[3]), (2, 4, &[])], &strings);
        let expected_v2169 = build_biome_packet(&[(0, 1, &[3]), (2, 4, &[])], &strings);

        let mut state = ConnState::new(2225);
        let mut w = PacketWrapper::new(&v2193);
        biome_definition_list(&mut w, &mut state, false).unwrap();
        assert_eq!(w.finish(), expected_v2169);

        let mut w_up = PacketWrapper::new(&expected_v2169);
        biome_definition_list(&mut w_up, &mut state, true).unwrap();
        assert_eq!(w_up.finish(), expected_v2169);
    }

    #[test]
    fn boss_event_inserts_and_removes_player_id() {
        let mut w2193 = Writer::new();
        w2193.write_varint64(42);
        w2193.write_u8(0); // Show
        w2193.write_string("Wither");
        w2193.write_string("Wither");
        w2193.write_f32_le(1.0);
        w2193.write_u8(0);
        w2193.write_u8(0);
        let v2193 = w2193.into_vec();

        let mut w_down = PacketWrapper::new(&v2193);
        boss_event(&mut w_down, false).unwrap();
        let v2169 = w_down.finish();

        // After boss_id=42 (0x54), player_id=0 (0x00) is inserted.
        assert_eq!(v2169.len(), v2193.len() + 1);
        assert_eq!(v2169[0], v2193[0]);
        assert_eq!(v2169[1], 0x00);
        assert_eq!(&v2169[2..], &v2193[1..]);

        let mut w_up = PacketWrapper::new(&v2169);
        boss_event(&mut w_up, true).unwrap();
        assert_eq!(w_up.finish(), v2193);
    }

    #[test]
    fn play_sound_round_trips_bypass_and_timing_optionals() {
        let mut w2169 = Writer::new();
        w2169.write_string("addon.weapon.hit");
        BlockPos::write(&mut w2169, &(10, 64, -20));
        w2169.write_f32_le(1.0);
        w2169.write_f32_le(0.9);
        w2169.write_varint(0);
        Optional::<UInt64Le>::write(&mut w2169, &Some(0xDEAD_BEEF));
        let v2169 = w2169.into_vec();

        let mut w_up = PacketWrapper::new(&v2169);
        play_sound(&mut w_up, true).unwrap();
        let v2193 = w_up.finish();
        assert_eq!(v2193.len(), v2169.len() + 3);

        let mut w_down = PacketWrapper::new(&v2193);
        play_sound(&mut w_down, false).unwrap();
        assert_eq!(w_down.finish(), v2169);
    }
}
