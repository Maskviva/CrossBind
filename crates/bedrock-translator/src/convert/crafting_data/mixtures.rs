use super::model::Ctx;
use bedrock_protocol::prelude::*;

fn map_id(ctx: &Ctx<'_>, old: i32) -> Option<i32> {
    if old == 0 {
        return Some(0);
    }
    ctx.names.get(ctx.ids.get(&old)?).copied()
}

fn group(
    r: &mut Reader<'_>,
    w: &mut Writer,
    mut row: impl FnMut(&mut Reader<'_>, &mut Writer) -> Result<bool>,
) -> Result<()> {
    let mut kept = 0;
    let mut data = Writer::new();
    for _ in 0..r.read_count()? {
        let mut entry = Writer::new();
        if row(r, &mut entry)? {
            kept += 1;
            data.write_bytes(entry.as_slice());
        }
    }
    w.write_count(kept);
    w.write_bytes(data.as_slice());
    Ok(())
}

pub(super) fn rewrite(r: &mut Reader<'_>, w: &mut Writer, ctx: &Ctx<'_>) -> Result<()> {
    for metadata in [true, false] {
        group(r, w, |r, w| {
            let mut valid = true;
            for _ in 0..3 {
                if let Some(id) = map_id(ctx, r.read_varint()?) {
                    w.write_varint(id);
                } else {
                    valid = false;
                }
                if metadata {
                    w.write_varint(r.read_varint()?);
                }
            }
            Ok(valid)
        })?;
    }
    group(r, w, |r, w| {
        let mix = r.read_varint()?;
        let id = map_id(ctx, mix >> 16);
        let mut valid = id.is_some();
        w.write_varint((id.unwrap_or(0) << 16) | (mix & 65535));
        let n = r.read_count()?;
        w.write_count(n);
        for _ in 0..n {
            if let Some(id) = map_id(ctx, r.read_varint()?) {
                w.write_varint(id);
            } else {
                valid = false;
            }
            w.write_varint(r.read_varint()?);
        }
        Ok(valid)
    })?;
    w.write_bool(r.read_bool()?);
    if r.remaining() != 0 {
        return Err(Error::Invalid("trailing crafting data"));
    }
    Ok(())
}
