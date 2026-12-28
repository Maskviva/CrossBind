use crate::PacketWrapper;
use bedrock_protocol::prelude::*;

pub(crate) fn inventory_content(w: &mut PacketWrapper, to_v1001: bool) -> Result<()> {
    w.passthrough::<UVarInt>()?;

    let content_count = w.passthrough::<UVarInt>()?;
    for _ in 0..content_count {
        convert_item(w, to_v1001)?;
    }

    w.passthrough::<Byte>()?;
    let has_dynamic = w.passthrough::<Bool>()?;
    if has_dynamic {
        w.passthrough::<UIntLe>()?;
    }

    convert_item(w, to_v1001)?;
    Ok(())
}

pub(crate) fn mob_armour(w: &mut PacketWrapper, to_v1001: bool) -> Result<()> {
    w.passthrough::<UVarInt64>()?;
    for _ in 0..5 {
        convert_item(w, to_v1001)?;
    }
    Ok(())
}

fn convert_item(w: &mut PacketWrapper, to_v1001: bool) -> Result<()> {
    if to_v1001 {
        w.map::<ItemInstance, ItemInstanceV975>()?;
    } else {
        w.map::<ItemInstanceV975, ItemInstance>()?;
    }
    Ok(())
}
