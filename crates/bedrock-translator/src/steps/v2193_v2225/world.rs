use crate::PacketWrapper;
use bedrock_protocol::prelude::*;

pub(super) fn animate(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    w.passthrough::<Byte>()?;
    w.passthrough::<UVarInt64>()?;
    w.passthrough::<FloatLe>()?;
    w.passthrough::<Optional<Str>>()?;
    if newer {
        w.write::<Byte>(0);
    } else {
        w.read::<Byte>()?;
    }
    Ok(())
}

pub(super) fn migration(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    crate::convert::level::header(w)?;
    if newer {
        w.map::<LevelSettingsV2168, LevelSettingsV2225>()?;
    } else {
        w.map::<LevelSettingsV2225, LevelSettingsV2168>()?;
    }
    crate::convert::level::translated_body(w)
}

pub(super) fn dimension_data(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    let count = w.passthrough::<UVarInt>()?;
    for _ in 0..count {
        w.passthrough::<Str>()?;
        for _ in 0..4 {
            w.passthrough::<VarInt>()?;
        }
        w.passthrough::<Uuid>()?;
        w.passthrough::<Str>()?;
        if newer {
            w.write::<VarInt>(128);
            w.write::<Bool>(true);
        } else {
            w.read::<VarInt>()?;
            w.read::<Bool>()?;
        }
    }
    w.passthrough_all();
    Ok(())
}

pub(super) fn biome_flag(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    let r = w.reader();
    for _ in 0..3 {
        r.read_varint()?;
    }
    r.read_uvarint()?;
    Optional::<VarInt>::read(r)?;
    r.read_bool()?;
    let count = r.read_count()?;
    r.skip(count * 8)?;
    let n = r.read_count()?;
    r.skip(n)?;
    let bytes = r.bytes_from(0);
    let is_client_biome_update = if !newer { r.read_bool()? } else { false };
    if r.remaining() != 0 {
        return Err(Error::Invalid("trailing chunk data"));
    }
    if is_client_biome_update {
        w.cancel();
        return Ok(());
    }
    w.writer().write_bytes(bytes);
    if newer {
        w.write::<Bool>(false);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::animate;
    use crate::PacketWrapper;

    #[test]
    fn animate_adds_and_drops_hand_byte() {
        // Real 2193 capture: SwingArm, runtime_id=376, data=0.0, swing_source=Some("build")
        let v2193 = [
            0x01, 0xf8, 0x02, 0x00, 0x00, 0x00, 0x00, 0x01, 0x05, b'b', b'u', b'i', b'l', b'd',
        ];
        let mut w_up = PacketWrapper::new(&v2193);
        animate(&mut w_up, true).unwrap();
        let v2225 = w_up.finish();
        assert_eq!(v2225.len(), v2193.len() + 1);
        assert_eq!(&v2225[..v2193.len()], &v2193);
        assert_eq!(v2225[v2193.len()], 0x00);

        let mut w_down = PacketWrapper::new(&v2225);
        animate(&mut w_down, false).unwrap();
        assert_eq!(w_down.finish(), v2193);
    }

    #[test]
    fn animate_handles_absent_swing_source() {
        let v2193 = [0x01, 0x32, 0x00, 0x00, 0x00, 0x00, 0x00];
        let mut w_up = PacketWrapper::new(&v2193);
        animate(&mut w_up, true).unwrap();
        let v2225 = w_up.finish();
        assert_eq!(v2225, [0x01, 0x32, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);

        let mut w_down = PacketWrapper::new(&v2225);
        animate(&mut w_down, false).unwrap();
        assert_eq!(w_down.finish(), v2193);
    }
}
