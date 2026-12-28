use super::bits::{read_bitset, write_bitset};
use super::transaction::{interaction, optional, write_optional};
use crate::PacketWrapper;
use crate::{item_remap::Hop, ConnState};
use bedrock_protocol::prelude::*;

pub(crate) const INPUT_FLAG_BITSET_SIZE_V1001: u32 = 65;
pub(crate) const FLAG_PERFORM_BLOCK_ACTIONS: u32 = 35;
pub(crate) const FLAG_CLIENT_PREDICTED_VEHICLE: u32 = 45;
pub(crate) const PLAYER_ACTION_START_BREAK: i32 = 0;
const INTERACTION: u32 = 34;
const REQUEST: u32 = 36;

pub(crate) fn auth_input(w: &mut PacketWrapper, s: &ConnState, h: Hop) -> Result<()> {
    let head = w.reader().read_bytes(32)?;
    let mut flags = read_flags(w, h.from)?;
    let input_mode = w.read::<UVarInt>()?;
    let play_mode = w.read::<UVarInt>()?;
    let model = if h.from < 2168 {
        w.read::<UVarInt>()? as i32
    } else {
        w.read::<VarInt>()?
    };
    let rotation = w.read::<Vec2>()?;
    let tick = w.read::<UVarInt64>()?;
    let delta = w.read::<Vec3>()?;
    let mut payload = PacketWrapper::new(w.reader().read_remaining());
    for flag in [INTERACTION, REQUEST, FLAG_PERFORM_BLOCK_ACTIONS] {
        let has = if h.from >= 2168 {
            optional(&mut payload, h.from)?
        } else {
            flags.contains(&flag)
        };
        if h.to >= 2168 {
            write_optional(&mut payload, h.to, has);
        }
        set_flag(&mut flags, flag, has);
        if has {
            match flag {
                INTERACTION => interaction(&mut payload, s, h)?,
                REQUEST => super::one_request(&mut payload, s, h)?,
                _ => block_actions(&mut payload, h)?,
            }
        }
    }
    let has_vehicle = flags.contains(&FLAG_CLIENT_PREDICTED_VEHICLE);
    let present = |w: &mut PacketWrapper| {
        if h.from < 2168 {
            Ok(has_vehicle)
        } else {
            optional(w, h.from)
        }
    };
    let angles = if present(&mut payload)? {
        Some(payload.read::<Vec2>()?)
    } else {
        None
    };
    let vehicle = if present(&mut payload)? {
        Some(payload.read::<VarInt64>()?)
    } else {
        None
    };
    let both = angles.is_some() && vehicle.is_some();
    set_flag(&mut flags, FLAG_CLIENT_PREDICTED_VEHICLE, both);
    if h.to >= 2168 {
        write_optional(&mut payload, h.to, angles.is_some());
    }
    if let Some(v) = angles.filter(|_| h.to >= 2168 || both) {
        payload.write::<Vec2>(v);
    }
    if h.to >= 2168 {
        write_optional(&mut payload, h.to, vehicle.is_some());
    }
    if let Some(v) = vehicle.filter(|_| h.to >= 2168 || both) {
        payload.write::<VarInt64>(v);
    }
    if h.to < 2168 || (h.from >= 2259) != (h.to >= 2259) {
        flags.retain(|f| *f < 65);
    }
    w.writer().write_bytes(head);
    write_flags(w, h.to, &flags);
    w.write::<UVarInt>(input_mode);
    w.write::<UVarInt>(play_mode);
    if h.to < 2168 {
        w.write::<UVarInt>(model as u32);
    } else {
        w.write::<VarInt>(model);
    }
    w.write::<Vec2>(rotation);
    w.write::<UVarInt64>(tick);
    w.write::<Vec3>(delta);
    w.writer().write_bytes(&payload.finish());
    Ok(())
}

fn read_flags(w: &mut PacketWrapper, p: u32) -> Result<Vec<u32>> {
    if p < 2168 {
        return read_bitset(w, INPUT_FLAG_BITSET_SIZE_V1001);
    }
    if p < 2193 && !w.read::<Bool>()? {
        return Ok(vec![]);
    }
    let n = w.reader().read_count()?;
    if n > 66 {
        return Err(Error::Invalid("too many input flags"));
    }
    let mut flags = Vec::with_capacity(n);
    for _ in 0..n {
        let flag = w.read::<VarInt>()? as u32;
        if flag >= 66 || flags.contains(&flag) {
            return Err(Error::Invalid("bad input flag"));
        }
        flags.push(flag);
    }
    Ok(flags)
}

fn write_flags(w: &mut PacketWrapper, p: u32, flags: &[u32]) {
    if p < 2168 {
        return write_bitset(w, flags, INPUT_FLAG_BITSET_SIZE_V1001);
    }
    if p < 2193 {
        w.write::<Bool>(true);
    }
    w.writer().write_count(flags.len());
    for &flag in flags {
        w.write::<VarInt>(flag as i32);
    }
}

fn set_flag(flags: &mut Vec<u32>, flag: u32, on: bool) {
    if !on {
        flags.retain(|f| *f != flag);
    } else if !flags.contains(&flag) {
        flags.push(flag);
    }
}

fn block_actions(w: &mut PacketWrapper, h: Hop) -> Result<()> {
    let count = if h.from >= 2168 {
        w.reader().read_count()?
    } else {
        w.read::<VarInt>()? as usize
    };
    if count > w.remaining() {
        return Err(Error::Invalid("bad block action count"));
    }
    if h.to >= 2168 {
        w.writer().write_count(count);
    } else {
        w.write::<VarInt>(count as i32);
    }
    for _ in 0..count {
        let action = w.passthrough::<VarInt>()?;
        let positioned = matches!(action, PLAYER_ACTION_START_BREAK | 1 | 18 | 26 | 27);
        let (pos, face) = if positioned || h.from >= 2168 {
            (w.read::<BlockPos>()?, w.read::<VarInt>()?)
        } else {
            ((0, 0, 0), 0)
        };
        if positioned || h.to >= 2168 {
            w.write::<BlockPos>(pos);
            w.write::<VarInt>(face);
        }
    }
    Ok(())
}
