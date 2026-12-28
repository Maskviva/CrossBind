use crate::PacketWrapper;
use bedrock_protocol::prelude::*;

fn field(r: &mut Reader) -> Result<()> {
    let n = r.read_uvarint()? as usize;
    r.skip(n)
}

fn skin_tail(r: &mut Reader) -> Result<()> {
    field(r)?;
    r.skip(8)?;
    field(r)?;
    for _ in 0..r.read_count()? {
        r.skip(8)?;
        field(r)?;
        r.read_uvarint()?;
        r.skip(4)?;
        r.read_uvarint()?;
    }
    r.skip(8)?;
    for _ in 0..6 {
        field(r)?;
    }
    r.skip(5)?;
    for _ in 0..r.read_count()? {
        field(r)?;
        r.skip(21)?;
        field(r)?;
    }
    for _ in 0..r.read_count()? {
        field(r)?;
        r.skip(16)?;
    }
    r.skip(5)?;
    field(r)?;
    field(r)
}

pub(super) fn players(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    w.passthrough_each(|w| {
        let variant = w.passthrough::<UVarInt>()?;
        w.passthrough::<Byte>()?;
        w.passthrough::<Uuid>()?;
        match variant {
            0 => return Ok(()),
            1 => (),
            _ => return Err(Error::Invalid("invalid player list variant")),
        }
        w.passthrough::<VarInt64>()?;
        w.passthrough::<Str>()?;
        w.passthrough::<Str>()?;
        let playfab = if newer { None } else { Some(w.read::<Str>()?) };
        let r = w.reader();
        let start = r.position();
        field(r)?;
        r.skip(4)?;
        field(r)?;
        let platform_and_skin = r.bytes_from(start);
        if let Some(id) = playfab {
            w.writer().write_bytes(platform_and_skin);
            w.write::<Str>(id);
        } else {
            let id = w.read::<Str>()?;
            w.write::<Str>(id);
            w.writer().write_bytes(platform_and_skin);
        }
        let r = w.reader();
        let start = r.position();
        skin_tail(r)?;
        r.skip(7)?;
        let tail = r.bytes_from(start);
        w.writer().write_bytes(tail);
        Ok(())
    })?;
    if w.has_remaining() {
        return Err(Error::Invalid("trailing player list data"));
    }
    Ok(())
}

pub(super) fn standalone(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    w.passthrough::<Uuid>()?;
    w.passthrough::<Str>()?;
    if newer {
        w.read::<Str>()?;
    } else {
        w.write::<Str>(String::new());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(modern: bool) -> Vec<u8> {
        let mut w = Writer::new();
        w.write_count(3);
        for i in 0..3 {
            w.write_bytes(if i == 1 { &[0, 1] } else { &[1, 0] });
            w.write_bytes(&[i; 16]);
            if i == 1 {
                continue;
            }
            w.write_varint64(i as i64 + 200);
            w.write_string("player");
            w.write_string("xuid");
            let playfab = if i == 0 { "pf0" } else { "different" };
            if modern {
                w.write_string(playfab);
            }
            w.write_string("platform");
            w.write_i32_le(7);
            w.write_string("skin");
            if !modern {
                w.write_string(playfab);
            }
            w.write_string("patch");
            w.write_bytes(&[0; 8 + 1 + 1 + 8 + 6 + 5 + 2 + 5]);
            w.write_string("false");
            w.write_string("skin-name");
            w.write_bytes(&[0; 7]);
        }
        w.into_vec()
    }

    #[test]
    fn mixed_add_remove_entries_move_each_playfab_id() {
        for newer in [true, false] {
            let bytes = list(!newer);
            let mut w = PacketWrapper::new(&bytes);
            players(&mut w, newer).unwrap();
            assert_eq!(w.finish(), list(newer));
            assert!(players(&mut PacketWrapper::new(&bytes[..bytes.len() - 1]), newer).is_err());
        }
    }

    #[test]
    fn standalone_skin_does_not_invent_a_playfab_id() {
        let prefix = [&[0; 16][..], &[1, b's']].concat();
        let old = [&prefix[..], &[2, b'p', b'f', 1, 2, 3]].concat();
        let mut w = PacketWrapper::new(&old);
        standalone(&mut w, true).unwrap();
        let bytes = w.finish();
        assert_eq!(bytes, [&prefix[..], &[1, 2, 3]].concat());
        let mut w = PacketWrapper::new(&bytes);
        standalone(&mut w, false).unwrap();
        assert_eq!(w.finish(), [&prefix[..], &[0, 1, 2, 3]].concat());
    }
}
