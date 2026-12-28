use super::shared::stack_at;
use crate::PacketWrapper;
use crate::{item_remap::Hop, ConnState};
use bedrock_protocol::prelude::*;

pub(crate) const TRANSACTION_ITEM_USE: u32 = 2;
const TRANSACTION_ITEM_USE_ON_ENTITY: u32 = 3;
pub(crate) const TRANSACTION_ITEM_RELEASE: u32 = 4;

pub(crate) fn transaction(w: &mut PacketWrapper, s: &ConnState, h: Hop) -> Result<()> {
    legacy(w, h, false)?;
    presence(w, h)?;
    let kind = w.passthrough::<UVarInt>()?;
    presence(w, h)?;
    w.passthrough_each(|w| action(w, s, h, 1001))?;
    match kind {
        0 | 1 => Ok(()),
        TRANSACTION_ITEM_USE => use_item(w, s, h, 1001),
        TRANSACTION_ITEM_USE_ON_ENTITY => {
            w.passthrough::<UVarInt64>()?;
            action_id(w, h, 1001)?;
            w.passthrough::<VarInt>()?;
            hand(w, h, 2225)?;
            stack_at(w, s, h, 1001, true)?;
            w.passthrough::<Vec3>()?;
            w.passthrough::<Vec3>()?;
            Ok(())
        }
        TRANSACTION_ITEM_RELEASE => {
            action_id(w, h, 1001)?;
            w.passthrough::<VarInt>()?;
            stack_at(w, s, h, 1001, true)?;
            w.passthrough::<Vec3>()?;
            hand(w, h, 2225)
        }
        _ => Err(Error::Invalid("invalid inventory transaction")),
    }
}

pub(super) fn interaction(w: &mut PacketWrapper, s: &ConnState, h: Hop) -> Result<()> {
    legacy(w, h, true)?;
    let present = !double(h.from) || optional(w, h.from)?;
    if double(h.to) {
        write_optional(w, h.to, present);
    }
    if present {
        w.passthrough_each(|w| action(w, s, h, 2168))?;
    } else if !double(h.to) {
        w.writer().write_count(0);
    }
    use_item(w, s, h, 2168)
}

fn double(p: u32) -> bool {
    (2168..2193).contains(&p)
}

pub(super) fn optional(w: &mut PacketWrapper, p: u32) -> Result<bool> {
    if double(p) && !w.read::<Bool>()? {
        return Ok(false);
    }
    w.read::<Bool>()
}

pub(super) fn write_optional(w: &mut PacketWrapper, p: u32, value: bool) {
    if double(p) {
        w.write::<Bool>(true);
    }
    w.write::<Bool>(value);
}

fn presence(w: &mut PacketWrapper, h: Hop) -> Result<()> {
    if (1001..2193).contains(&h.from) && !w.read::<Bool>()? {
        return Err(Error::Invalid("missing inventory transaction field"));
    }
    if (1001..2193).contains(&h.to) {
        w.write::<Bool>(true);
    }
    Ok(())
}

fn legacy(w: &mut PacketWrapper, h: Hop, embedded: bool) -> Result<()> {
    let id = w.passthrough::<VarInt>()?;
    let threshold = if embedded { 2168 } else { 1001 };
    let implied = if embedded {
        id < -1 && id & 1 == 0
    } else {
        id != 0
    };
    let present = if h.from >= threshold {
        w.read::<Bool>()?
    } else {
        implied
    };
    let write = if h.to >= threshold {
        w.write::<Bool>(present);
        present
    } else {
        implied
    };
    if present {
        let start = w.reader().position();
        let count = w.reader().read_count()?;
        for _ in 0..count {
            w.reader().read_u8()?;
            let n = w.reader().read_count()?;
            w.reader().skip(n)?;
        }
        if write {
            let bytes = w.reader().bytes_from(start);
            w.writer().write_bytes(bytes);
        }
    } else if write {
        w.writer().write_count(0);
    }
    Ok(())
}

fn action(w: &mut PacketWrapper, s: &ConnState, h: Hop, wide: u32) -> Result<()> {
    let source = w.passthrough::<UVarInt>()?;
    let container = matches!(source, 0 | 99999);
    let world = source == 2;
    let (window, flags) = if h.from < wide {
        (
            if container {
                Some(w.read::<VarInt>()?)
            } else {
                None
            },
            if world {
                Some(w.read::<UVarInt>()?)
            } else {
                None
            },
        )
    } else {
        let first = if h.from == 1001 {
            w.read::<Bool>()?;
            w.read::<Bool>()?
        } else {
            optional(w, h.from)?
        };
        let window = if first {
            Some(w.read::<SByte>()? as i32)
        } else {
            None
        };
        let second = if h.from == 1001 {
            w.read::<Bool>()?;
            w.read::<Bool>()?
        } else {
            optional(w, h.from)?
        };
        let flags = if second {
            Some(w.read::<UVarInt>()?)
        } else {
            None
        };
        (window, flags)
    };
    if h.to < wide {
        if container {
            w.write::<VarInt>(window.ok_or(Error::Invalid("missing container"))?);
        }
        if world {
            w.write::<UVarInt>(flags.ok_or(Error::Invalid("missing world flags"))?);
        }
    } else {
        let layout = if h.to == 1001 { 2168 } else { h.to };
        write_optional(w, layout, window.is_some());
        if let Some(id) = window {
            w.write::<SByte>(id as i8);
        }
        write_optional(w, layout, flags.is_some());
        if let Some(flags) = flags {
            w.write::<UVarInt>(flags);
        }
    }
    w.passthrough::<UVarInt>()?;
    stack_at(w, s, h, wide, true)?;
    stack_at(w, s, h, wide, true)
}

fn hand(w: &mut PacketWrapper, h: Hop, version: u32) -> Result<()> {
    let value = if h.from >= version {
        w.read::<Byte>()?
    } else {
        0
    };
    if h.to >= version {
        w.write::<Byte>(value);
    }
    Ok(())
}

fn action_id(w: &mut PacketWrapper, h: Hop, wide: u32) -> Result<()> {
    let id = if h.from >= wide {
        w.read::<VarInt>()?
    } else {
        w.read::<UVarInt>()? as i32
    };
    if h.to >= wide {
        w.write::<VarInt>(id);
    } else {
        w.write::<UVarInt>(id as u32);
    }
    Ok(())
}

fn narrow(w: &mut PacketWrapper, h: Hop, version: u32) -> Result<()> {
    let value = if h.from >= version {
        w.read::<Byte>()?
    } else {
        u8::try_from(w.read::<UVarInt>()?)
            .map_err(|_| Error::Invalid("invalid interaction field"))?
    };
    if h.to >= version {
        w.write::<Byte>(value);
    } else {
        w.write::<UVarInt>(value.into());
    }
    Ok(())
}

fn use_item(w: &mut PacketWrapper, s: &ConnState, h: Hop, wide: u32) -> Result<()> {
    action_id(w, h, wide)?;
    narrow(w, h, wide)?;
    let pos = if h.from >= 944 {
        w.read::<BlockPos>()?
    } else {
        w.read::<NetworkBlockPos>()?
    };
    if h.to >= 944 {
        w.write::<BlockPos>(pos);
    } else {
        w.write::<NetworkBlockPos>(pos);
    }
    let face = if h.from >= wide {
        w.read::<SByte>()? as i32
    } else {
        w.read::<VarInt>()?
    };
    if h.to >= wide {
        w.write::<SByte>(face as i8);
    } else {
        w.write::<VarInt>(face);
    }
    w.passthrough::<VarInt>()?;
    hand(w, h, 2193)?;
    stack_at(w, s, h, wide, true)?;
    w.passthrough::<Vec3>()?;
    w.passthrough::<Vec3>()?;
    let clicked = w.read::<UVarInt>()?;
    let runtime = h
        .source()
        .default_block_name(clicked)
        .and_then(|name| h.target().blocks.get(name))
        .copied()
        .unwrap_or(clicked);
    w.write::<UVarInt>(runtime);
    narrow(w, h, 1001)?;
    hand(w, h, 944)
}
