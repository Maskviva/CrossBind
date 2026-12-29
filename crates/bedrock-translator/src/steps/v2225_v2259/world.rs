use crate::PacketWrapper;
use bedrock_protocol::prelude::*;

/// Protocol 2259 (1.26.70) appended field 9 `Attach Options`
/// (`Optional<SoundAttachOptions>`, containing `Entity To Attach To ID: ActorRuntimeID`)
/// to `PlaySoundPacket` (ID 86).
pub(super) fn play_sound(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    w.passthrough::<Str>()?;
    w.passthrough::<BlockPos>()?;
    w.passthrough::<FloatLe>()?;
    w.passthrough::<FloatLe>()?;
    w.passthrough::<VarInt>()?;
    w.passthrough::<Bool>()?;
    w.passthrough::<Optional<UInt64Le>>()?;
    w.passthrough::<Optional<FloatLe>>()?;
    w.passthrough::<Optional<FloatLe>>()?;
    if newer {
        w.write::<Bool>(false);
    } else if w.read::<Bool>()? {
        w.read::<UVarInt64>()?;
    }
    if w.has_remaining() {
        return Err(Error::Invalid("trailing PlaySound bytes"));
    }
    Ok(())
}

/// Protocol 2259 (1.26.70) appended field 4 `Server Transfer Settings`
/// (`Optional<TransferPlayerUIOptions>`) to `TransferPacket` (ID 85).
pub(super) fn transfer(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    let r = w.reader();
    let start = r.position();
    r.read_string()?; // server_address
    r.read_u16_le()?; // server_port
    r.read_bool()?; // reload_world
    if r.read_bool()? {
        // gatheringsConfig (same layout as StartGamePacket join info)
        Uuid::read(r)?;
        r.read_string()?;
        Optional::<Uuid>::read(r)?;
        Optional::<Str>::read(r)?;
        r.read_string()?;
        Optional::<Uuid>::read(r)?;
        Optional::<Str>::read(r)?;
        Optional::<Str>::read(r)?;
    }
    let data = r.bytes_from(start);
    w.writer().write_bytes(data);
    if newer {
        w.write::<Bool>(false);
    } else if w.read::<Bool>()? {
        // TransferPlayerUIOptions
        w.read::<Optional<Str>>()?; // title_text
        w.read::<Optional<Str>>()?; // body_text
        w.read::<Optional<Bool>>()?; // title_visible
        w.read::<Optional<Bool>>()?; // body_visible
        w.read::<Optional<Str>>()?; // cancel_button_text
        w.read::<Optional<Bool>>()?; // cancel_button_visible
        w.read::<Optional<FloatLe>>()?; // cancel_button_delay_seconds
    }
    if w.has_remaining() {
        return Err(Error::Invalid("trailing Transfer bytes"));
    }
    Ok(())
}

/// Protocol 2259 (1.26.70) added `CurrentCmdVersion` enum values
/// (`GameTestRunSetMultiTag` = 56, `SameActorBlockReplacementRetainsItemsFix` = 57)
/// to `CommandRequestPacket` (ID 77). Protocol 2225 (1.26.60) rejects unknown
/// `CurrentCmdVersion` strings in `readNoHeader` with a terminating violation.
pub(super) fn command_request(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    let r = w.reader();
    let start = r.position();
    r.read_string()?; // command
    r.read_string()?; // origin.type (string since v898)
    Uuid::read(r)?; // origin.uuid
    r.read_string()?; // origin.request_id
    r.read_i64_le()?; // origin.player_id
    r.read_bool()?; // is_internal
    let prefix = r.bytes_from(start);
    let version = r.read_string()?;
    w.writer().write_bytes(prefix);
    if !newer
        && !version.eq_ignore_ascii_case("latest")
        && !version.eq_ignore_ascii_case("firstversion")
    {
        w.writer().write_string("latest");
    } else {
        w.writer().write_string(&version);
    }
    if w.has_remaining() {
        return Err(Error::Invalid("trailing CommandRequest bytes"));
    }
    Ok(())
}

/// Protocol 2259 (1.26.70) appended field 8 `Last Output Is Raw Message` (`bool`)
/// to `CommandBlockUpdatePacket` (ID 78).
pub(super) fn command_block_update(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    let r = w.reader();
    let start = r.position();
    if r.read_bool()? {
        // BlockCommandData
        BlockPos::read(r)?;
        r.read_uvarint()?; // command_block_mode
        r.read_bool()?; // redstone_mode
        r.read_bool()?; // is_conditional
    } else {
        // EntityCommandTarget
        r.read_uvarint64()?; // target_runtime_id
    }
    r.read_string()?; // command
    r.read_string()?; // last_output
    r.read_string()?; // name
    r.read_string()?; // filtered_name
    r.read_bool()?; // track_output
    r.read_i32_le()?; // tick_delay
    r.read_bool()?; // execute_on_first_tick
    let data = r.bytes_from(start);
    w.writer().write_bytes(data);
    if newer {
        w.write::<Bool>(false);
    } else {
        w.read::<Bool>()?;
    }
    if w.has_remaining() {
        return Err(Error::Invalid("trailing CommandBlockUpdate bytes"));
    }
    Ok(())
}

/// Protocol 2259 (1.26.70) appended `raw_message` (`Optional<Str>`) to each
/// `CommandOutputMessage` entry in `CommandOutputPacket` (ID 79).
pub(super) fn command_output(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    let r = w.reader();
    let start = r.position();
    r.read_string()?; // origin.type (string since v898)
    Uuid::read(r)?; // origin.uuid
    r.read_string()?; // origin.request_id
    r.read_i64_le()?; // origin.player_id
    r.read_string()?; // output_type (string since v898)
    r.read_u32_le()?; // success_count
    let prefix = r.bytes_from(start);
    w.writer().write_bytes(prefix);

    w.passthrough_each(|w| {
        w.passthrough::<Str>()?; // message_id
        w.passthrough::<Bool>()?; // internal
        w.passthrough_each(|w| w.passthrough::<Str>().map(drop))?; // parameters
        if newer {
            w.write::<Bool>(false); // raw_message: None
        } else {
            w.read::<Optional<Str>>()?; // raw_message
        }
        Ok(())
    })?;

    w.passthrough::<Optional<Str>>()?; // data_set
    if w.has_remaining() {
        return Err(Error::Invalid("trailing CommandOutput bytes"));
    }
    Ok(())
}

/// Protocol 2259 (1.26.70) appended field 4 `KeepStructureVoid` (`bool`)
/// to `StructureBlockUpdatePacket` (ID 90).
pub(super) fn structure_block_update(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    let r = w.reader();
    let start = r.position();
    BlockPos::read(r)?; // block_position
                        // StructureEditorData
    r.read_string()?; // structure_name.unredacted
    Optional::<Str>::read(r)?; // structure_name.redacted
    r.read_string()?; // data_field
    r.read_bool()?; // should_include_players
    r.read_bool()?; // should_show_bounding_box
    r.read_varint()?; // structure_block_type
                      // StructureSettings
    r.read_string()?; // structure_palette_name
    r.read_bool()?; // should_ignore_entities
    r.read_bool()?; // should_ignore_blocks
    r.read_bool()?; // should_allow_non_ticking_player_and_ticking_area_chunks
    BlockPos::read(r)?; // structure_size
    BlockPos::read(r)?; // structure_offset
    r.read_varint64()?; // last_edit_player
    r.read_u8()?; // rotation
    r.read_u8()?; // mirror
    r.read_u8()?; // animation_mode
    r.read_f32_le()?; // animation_seconds
    r.read_f32_le()?; // integrity_value
    r.read_u32_le()?; // integrity_seed
    Vec3::read(r)?; // rotation_pivot
    r.read_u8()?; // redstone_save_mode
    r.read_bool()?; // trigger
    r.read_bool()?; // is_waterlogged
    let data = r.bytes_from(start);
    w.writer().write_bytes(data);
    if newer {
        w.write::<Bool>(false);
    } else {
        w.read::<Bool>()?;
    }
    if w.has_remaining() {
        return Err(Error::Invalid("trailing StructureBlockUpdate bytes"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_v2225_play_sound(
        name: &str,
        handle: Option<u64>,
        playback_pos: Option<f32>,
        start_delay: Option<f32>,
    ) -> Vec<u8> {
        let mut w = Writer::new();
        w.write_string(name);
        BlockPos::write(&mut w, &(100, 64, -200));
        w.write_f32_le(1.0);
        w.write_f32_le(1.0);
        w.write_varint(0); // loop_count
        w.write_bool(false); // bypass_listener_range_check
        Optional::<UInt64Le>::write(&mut w, &handle);
        Optional::<FloatLe>::write(&mut w, &playback_pos);
        Optional::<FloatLe>::write(&mut w, &start_delay);
        w.into_vec()
    }

    #[test]
    fn play_sound_appends_and_strips_attach_options() {
        let v2225 = build_v2225_play_sound("addon.weapon.slash", None, None, None);

        // 2225 -> 2259 appends 1 byte (has_attach_options = false)
        let mut w_up = PacketWrapper::new(&v2225);
        play_sound(&mut w_up, true).unwrap();
        let v2259 = w_up.finish();
        assert_eq!(v2259.len(), v2225.len() + 1);
        assert_eq!(&v2259[..v2225.len()], v2225.as_slice());
        assert_eq!(*v2259.last().unwrap(), 0);

        // 2259 (None) -> 2225 round-trips cleanly
        let mut w_down = PacketWrapper::new(&v2259);
        play_sound(&mut w_down, false).unwrap();
        assert_eq!(w_down.finish(), v2225);

        // 2259 (Some(ActorRuntimeID)) -> 2225 strips both flag and ActorRuntimeID
        let v2225_rich = build_v2225_play_sound(
            "addon.weapon.crit",
            Some(0x1234_5678),
            Some(0.25),
            Some(0.1),
        );
        let mut v2259_attached = v2225_rich.clone();
        let mut tail = Writer::new();
        tail.write_bool(true);
        tail.write_uvarint64(987654);
        v2259_attached.extend_from_slice(&tail.into_vec());

        let mut w_down_attached = PacketWrapper::new(&v2259_attached);
        play_sound(&mut w_down_attached, false).unwrap();
        assert_eq!(w_down_attached.finish(), v2225_rich);
    }

    #[test]
    fn transfer_appends_and_strips_ui_options() {
        let mut w = Writer::new();
        w.write_string("play.example.com");
        w.write_u16_le(19132);
        w.write_bool(false);
        w.write_bool(false); // no gatheringsConfig
        let v2225_simple = w.into_vec();

        let mut w_up = PacketWrapper::new(&v2225_simple);
        transfer(&mut w_up, true).unwrap();
        let v2259_simple = w_up.finish();
        assert_eq!(v2259_simple.len(), v2225_simple.len() + 1);
        assert_eq!(*v2259_simple.last().unwrap(), 0);

        let mut w_down = PacketWrapper::new(&v2259_simple);
        transfer(&mut w_down, false).unwrap();
        assert_eq!(w_down.finish(), v2225_simple);

        // With gatheringsConfig + full TransferPlayerUIOptions
        let mut w = Writer::new();
        w.write_string("lobby.example.com");
        w.write_u16_le(19133);
        w.write_bool(true);
        w.write_bool(true);
        Uuid::write(&mut w, &MceUuid { msb: 1, lsb: 2 });
        w.write_string("exp");
        Optional::<Uuid>::write(&mut w, &Some(MceUuid { msb: 3, lsb: 4 }));
        Optional::<Str>::write(&mut w, &Some("world".to_string()));
        w.write_string("creator");
        Optional::<Uuid>::write(&mut w, &None);
        Optional::<Str>::write(&mut w, &None);
        Optional::<Str>::write(&mut w, &Some("extra".to_string()));
        let v2225_full = w.into_vec();

        let mut v2259_full = v2225_full.clone();
        let mut tail = Writer::new();
        tail.write_bool(true);
        Optional::<Str>::write(&mut tail, &Some("Transferring".to_string()));
        Optional::<Str>::write(&mut tail, &Some("Please wait".to_string()));
        Optional::<Bool>::write(&mut tail, &Some(true));
        Optional::<Bool>::write(&mut tail, &Some(true));
        Optional::<Str>::write(&mut tail, &Some("Cancel".to_string()));
        Optional::<Bool>::write(&mut tail, &Some(false));
        Optional::<FloatLe>::write(&mut tail, &Some(3.5));
        v2259_full.extend_from_slice(&tail.into_vec());

        let mut w_down_full = PacketWrapper::new(&v2259_full);
        transfer(&mut w_down_full, false).unwrap();
        assert_eq!(w_down_full.finish(), v2225_full);

        // Trailing bytes are rejected
        let mut extra = v2259_simple.clone();
        extra.push(0);
        let mut w_bad = PacketWrapper::new(&extra);
        assert!(transfer(&mut w_bad, false).is_err());
    }

    #[test]
    fn command_block_update_handles_block_and_entity_targets() {
        for is_block in [true, false] {
            let mut w = Writer::new();
            w.write_bool(is_block);
            if is_block {
                BlockPos::write(&mut w, &(12, -40, 300));
                w.write_uvarint(1); // repeating
                w.write_bool(true);
                w.write_bool(false);
            } else {
                w.write_uvarint64(4242);
            }
            w.write_string("say hello");
            w.write_string("last");
            w.write_string("cmd");
            w.write_string("");
            w.write_bool(true);
            w.write_i32_le(20);
            w.write_bool(false);
            let v2225 = w.into_vec();

            let mut w_up = PacketWrapper::new(&v2225);
            command_block_update(&mut w_up, true).unwrap();
            let v2259 = w_up.finish();
            assert_eq!(v2259.len(), v2225.len() + 1);
            assert_eq!(*v2259.last().unwrap(), 0);

            let mut v2259_raw = v2225.clone();
            v2259_raw.push(1);
            let mut w_down = PacketWrapper::new(&v2259_raw);
            command_block_update(&mut w_down, false).unwrap();
            assert_eq!(w_down.finish(), v2225);
        }
    }

    #[test]
    fn structure_block_update_appends_and_strips_keep_structure_void() {
        let mut w = Writer::new();
        BlockPos::write(&mut w, &(10, 64, -5));
        w.write_string("mystructure");
        Optional::<Str>::write(&mut w, &Some("filtered".to_string()));
        w.write_string("");
        w.write_bool(false);
        w.write_bool(true);
        w.write_varint(1); // Save
        w.write_string("default");
        w.write_bool(false);
        w.write_bool(false);
        w.write_bool(false);
        BlockPos::write(&mut w, &(5, 5, 5));
        BlockPos::write(&mut w, &(0, -1, 0));
        w.write_varint64(12345);
        w.write_u8(1); // rotation
        w.write_u8(0); // mirror
        w.write_u8(0); // animation_mode
        w.write_f32_le(0.0);
        w.write_f32_le(100.0);
        w.write_u32_le(0);
        Vec3::write(&mut w, &(0.0, 0.0, 0.0));
        w.write_u8(1); // redstone_save_mode
        w.write_bool(false); // trigger
        w.write_bool(false); // is_waterlogged
        let v2225 = w.into_vec();

        let mut w_up = PacketWrapper::new(&v2225);
        structure_block_update(&mut w_up, true).unwrap();
        let v2259 = w_up.finish();
        assert_eq!(v2259.len(), v2225.len() + 1);
        assert_eq!(*v2259.last().unwrap(), 0);

        let mut v2259_keep_void = v2225.clone();
        v2259_keep_void.push(1);
        let mut w_down = PacketWrapper::new(&v2259_keep_void);
        structure_block_update(&mut w_down, false).unwrap();
        assert_eq!(w_down.finish(), v2225);
    }

    #[test]
    fn command_output_appends_and_strips_raw_message() {
        let mut w = Writer::new();
        w.write_string("player");
        Uuid::write(&mut w, &MceUuid { msb: 1, lsb: 2 });
        w.write_string("");
        w.write_i64_le(42);
        w.write_string("alloutput");
        w.write_u32_le(1);
        w.write_count(2);
        // message 0
        w.write_string("commands.clear.success");
        w.write_bool(false);
        w.write_count(2);
        w.write_string("Steve");
        w.write_string("3");
        // message 1
        w.write_string("commands.generic.success");
        w.write_bool(true);
        w.write_count(0);
        Optional::<Str>::write(&mut w, &None); // data_set
        let v2225 = w.into_vec();

        // 2225 -> 2259 appends one `false` byte per message
        let mut w_up = PacketWrapper::new(&v2225);
        command_output(&mut w_up, true).unwrap();
        let v2259 = w_up.finish();
        assert_eq!(v2259.len(), v2225.len() + 2);

        // 2259 (raw_message = None) -> 2225 round-trips cleanly
        let mut w_down = PacketWrapper::new(&v2259);
        command_output(&mut w_down, false).unwrap();
        assert_eq!(w_down.finish(), v2225);

        // 2259 (raw_message = Some(...)) -> 2225 strips both flag and string
        let mut w = Writer::new();
        w.write_string("player");
        Uuid::write(&mut w, &MceUuid { msb: 1, lsb: 2 });
        w.write_string("");
        w.write_i64_le(42);
        w.write_string("alloutput");
        w.write_u32_le(1);
        w.write_count(1);
        w.write_string("commands.me.output");
        w.write_bool(false);
        w.write_count(1);
        w.write_string("Steve");
        Optional::<Str>::write(&mut w, &Some("raw text".to_string()));
        Optional::<Str>::write(&mut w, &Some(r#"{"k":1}"#.to_string()));
        let v2259_raw = w.into_vec();

        let mut w_down_raw = PacketWrapper::new(&v2259_raw);
        command_output(&mut w_down_raw, false).unwrap();
        let stripped = w_down_raw.finish();

        let mut w_reup = PacketWrapper::new(&stripped);
        command_output(&mut w_reup, true).unwrap();
        assert_eq!(w_reup.finish().len(), stripped.len() + 1);
    }
}
