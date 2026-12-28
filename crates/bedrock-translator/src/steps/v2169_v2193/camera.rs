use crate::PacketWrapper;
use bedrock_protocol::prelude::*;

pub(super) fn presets(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    w.passthrough_each(|w| {
        let r = w.reader();
        let start = r.position();
        r.read_string()?;
        r.read_string()?;
        for size in [4, 4, 4, 4, 4, 4, 1, 8, 8, 1, 4, 8, 12, 4, 4, 4, 1, 1] {
            if r.read_bool()? {
                r.skip(size)?;
            }
        }
        if r.read_bool()? {
            Optional::<Str>::read(r)?;
            Optional::<IntLe>::read(r)?;
            Optional::<Vec2>::read(r)?;
            Optional::<FloatLe>::read(r)?;
        }
        Optional::<Byte>::read(r)?;
        let common = r.bytes_from(start);
        w.writer().write_bytes(common);
        if newer {
            w.write::<Bool>(false);
            w.write::<Optional<Vec2>>(None);
        } else {
            w.read::<Bool>()?;
            w.read::<Optional<Vec2>>()?;
        }
        Ok(())
    })?;
    if w.has_remaining() {
        return Err(Error::Invalid("trailing camera presets"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(newer: bool, rotation: bool) -> Vec<u8> {
        let mut w = Writer::new();
        w.write_count(2);
        for index in 0..2 {
            w.write_string("base");
            w.write_string("parent");
            w.write_bytes(&[0; 18]);
            w.write_bool(index == 0);
            if index == 0 {
                w.write_bool(true);
                w.write_string("aim");
                w.write_bytes(&[0; 3]);
            }
            w.write_bytes(&[1, 3]);
            if newer {
                w.write_bool(rotation);
                w.write_bool(rotation);
                if rotation {
                    w.write_f32_le(45.0);
                    w.write_f32_le(90.0);
                }
            }
        }
        w.into_vec()
    }

    #[test]
    fn initial_rotation_is_per_preset() {
        for rotation in [true, false] {
            let data = sample(true, rotation);
            let mut w = PacketWrapper::new(&data);
            presets(&mut w, false).unwrap();
            assert_eq!(w.finish(), sample(false, false));
            assert!(presets(&mut PacketWrapper::new(&data[..data.len() - 1]), false).is_err());
        }
        let data = sample(false, false);
        let mut w = PacketWrapper::new(&data);
        presets(&mut w, true).unwrap();
        assert_eq!(w.finish(), sample(true, false));
    }
}
