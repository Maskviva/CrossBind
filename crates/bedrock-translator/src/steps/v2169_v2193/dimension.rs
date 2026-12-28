use crate::PacketWrapper;
use bedrock_protocol::prelude::*;

pub(super) fn convert(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    let count = w.passthrough::<UVarInt>()?;
    for _ in 0..count {
        w.passthrough::<Str>()?;
        if newer {
            let max_y = w.read::<VarInt>()?;
            let min_y = w.read::<VarInt>()?;
            w.write::<VarInt>(min_y);
            w.write::<VarInt>(max_y.wrapping_sub(min_y));
        } else {
            let min_y = w.read::<VarInt>()?;
            let height_range = w.read::<VarInt>()?;
            w.write::<VarInt>(min_y.wrapping_add(height_range));
            w.write::<VarInt>(min_y);
        }
        w.passthrough::<VarInt>()?;
        w.passthrough::<VarInt>()?;
        w.passthrough::<Uuid>()?;
        if newer {
            w.write::<Str>(String::new());
        } else {
            w.read::<Str>()?;
        }
    }
    w.passthrough_all();
    Ok(())
}
