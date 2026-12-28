use super::creative::map_item;
use crate::PacketWrapper;
use bedrock_protocol::prelude::*;

pub(crate) fn inventory_content(w: &mut PacketWrapper, to_v2168: bool) -> Result<()> {
    w.passthrough::<UVarInt>()?;
    let count = w.passthrough::<UVarInt>()?;
    for _ in 0..count {
        convert_item(w, to_v2168)?;
    }
    w.passthrough::<Byte>()?;
    w.passthrough::<Optional<UIntLe>>()?;
    convert_item(w, to_v2168)?;
    w.passthrough_all();
    Ok(())
}

pub(crate) fn inventory_slot(w: &mut PacketWrapper, to_v2168: bool) -> Result<()> {
    w.passthrough::<UVarInt>()?;
    w.passthrough::<UVarInt>()?;
    if w.passthrough::<Bool>()? {
        w.passthrough::<Byte>()?;
        w.passthrough::<Optional<UIntLe>>()?;
    }
    if w.passthrough::<Bool>()? {
        convert_item(w, to_v2168)?;
    }
    convert_item(w, to_v2168)?;
    w.passthrough_all();
    Ok(())
}

pub(crate) fn player_equipment(w: &mut PacketWrapper, to_v2168: bool) -> Result<()> {
    w.passthrough::<UVarInt64>()?;
    convert_item(w, to_v2168)?;
    w.passthrough_all();
    Ok(())
}

pub(crate) fn mob_armor_equipment(w: &mut PacketWrapper, to_v2168: bool) -> Result<()> {
    w.passthrough::<UVarInt64>()?;
    for _ in 0..5 {
        convert_item(w, to_v2168)?;
    }
    w.passthrough_all();
    Ok(())
}

fn convert_item(w: &mut PacketWrapper, to_v2168: bool) -> Result<()> {
    if to_v2168 {
        map_item::<ItemInstanceV975, ItemInstanceV2168>(w)
    } else {
        map_item::<ItemInstanceV2168, ItemInstanceV975>(w)
    }
}

pub(crate) fn convert_legacy_item(w: &mut PacketWrapper, to_v2168: bool) -> Result<()> {
    if to_v2168 {
        map_item::<ItemInstance, ItemInstanceV2168>(w)
    } else {
        map_item::<ItemInstanceV2168, ItemInstance>(w)
    }
}
