use crate::item_remap::{Hop, BAT, BAT_EGG, DIRT};
use crate::packet_ids::ids::*;
use crate::ConnState;
use crate::PacketWrapper;
use bedrock_protocol::prelude::*;

const PLAYER_ONLY_UI: u32 = 124;
const PLAYER_ONLY_UI_SLOTS_LEGACY: usize = 54;
const PLAYER_ONLY_UI_SLOTS_V2225: usize = 57;

pub(crate) fn actor_registry(w: &mut PacketWrapper, state: &mut ConnState, hop: Hop) -> Result<()> {
    let mut actors = ActorIdentifiers::read(w.reader().read_remaining())?;
    let mut seen = std::collections::HashSet::new();
    if actors.entries.iter().any(|(name, _)| !seen.insert(*name)) {
        return Err(Error::Invalid("duplicate actor identifier"));
    }
    if hop.from == state.server_protocol {
        state.server_actors = Some(seen.into_iter().map(str::to_owned).collect());
    }
    let before = actors.entries.len();
    actors
        .entries
        .retain(|(name, _)| hop.actor_known(state, name));
    if crate::diag::enabled() {
        let custom = actors
            .entries
            .iter()
            .filter(|(name, _)| crate::item_remap::addon(name))
            .count();
        state.notices.push(format!(
            "actor registry {} -> {}: {before} -> {}, add-ons kept={custom}",
            hop.from,
            hop.to,
            actors.entries.len()
        ));
    }
    actors.write(w.writer());
    Ok(())
}

pub(crate) fn rewrite(
    w: &mut PacketWrapper,
    state: &mut ConnState,
    hop: Hop,
    id: u16,
) -> Result<()> {
    let stack = |w: &mut PacketWrapper| -> Result<()> {
        let wide = match id {
            INVENTORY_SLOT | PLAYER_EQUIPMENT => 975,
            ADD_PLAYER | ADD_ITEM_ACTOR => 2168,
            _ => 1001,
        };
        stack_at(w, state, hop, wide, false)
    };
    match id {
        INVENTORY_CONTENT => {
            let inventory_id = w.passthrough::<UVarInt>()?;
            if inventory_id == PLAYER_ONLY_UI && (hop.from < 2225) != (hop.to < 2225) {
                let target = if hop.to >= 2225 {
                    PLAYER_ONLY_UI_SLOTS_V2225
                } else {
                    PLAYER_ONLY_UI_SLOTS_LEGACY
                };
                let count = w.reader().read_count()?;
                w.writer().write_count(target);
                let keep = count.min(target);
                for _ in 0..keep {
                    stack(w)?;
                }
                for _ in keep..count {
                    w.read::<ItemInstanceV2168>()?;
                }
                for _ in keep..target {
                    w.write::<ItemInstanceV2168>(Item::default());
                }
            } else {
                w.passthrough_each(stack)?;
            }
            container(w)?;
            stack(w)?;
        }
        INVENTORY_SLOT => {
            let inventory_id = w.passthrough::<UVarInt>()?;
            let slot = w.passthrough::<UVarInt>()?;
            if inventory_id == PLAYER_ONLY_UI
                && hop.from >= 2225
                && hop.to < 2225
                && slot as usize >= PLAYER_ONLY_UI_SLOTS_LEGACY
            {
                w.cancel();
                return Ok(());
            }
            if hop.from < 975 || w.passthrough::<Bool>()? {
                container(w)?;
            }
            if hop.from < 975 || w.passthrough::<Bool>()? {
                stack(w)?;
            }
            stack(w)?;
        }
        PLAYER_EQUIPMENT | MOB_ARMOR_EQUIPMENT => {
            w.passthrough::<UVarInt64>()?;
            for _ in 0..if id == PLAYER_EQUIPMENT { 1 } else { 5 } {
                stack(w)?;
            }
        }
        ADD_PLAYER => {
            w.passthrough::<Uuid>()?;
            w.passthrough::<Str>()?;
            w.passthrough::<UVarInt64>()?;
            w.passthrough::<Str>()?;
            for _ in 0..3 {
                w.passthrough::<Vec3>()?;
            }
            stack(w)?;
            if super::passenger::changes(hop) {
                w.passthrough::<VarInt>()?;
                super::passenger::tail(w, hop, true)?;
            }
        }
        ADD_ITEM_ACTOR => {
            w.passthrough::<VarInt64>()?;
            w.passthrough::<UVarInt64>()?;
            stack(w)?;
        }
        ADD_ACTOR => actor(w, state, hop)?,
        CREATIVE_CONTENT => creative(w, state, hop)?,
        _ => unreachable!(),
    }
    Ok(())
}

pub(super) fn stack_at(
    w: &mut PacketWrapper,
    state: &ConnState,
    hop: Hop,
    wide: u32,
    change_layout: bool,
) -> Result<()> {
    let mut item = if hop.from < wide {
        w.read::<ItemInstance>()?
    } else if hop.from < 2168 {
        w.read::<ItemInstanceV975>()?
    } else {
        w.read::<ItemInstanceV2168>()?
    };
    hop.item(state, &mut item)?;
    let dest = if change_layout { hop.to } else { hop.from };
    if dest < wide {
        w.write::<ItemInstance>(item)
    } else if dest < 2168 {
        w.write::<ItemInstanceV975>(item)
    } else {
        w.write::<ItemInstanceV2168>(item)
    };
    Ok(())
}

fn container(w: &mut PacketWrapper) -> Result<()> {
    w.passthrough::<Byte>()?;
    w.passthrough::<Optional<UIntLe>>()?;
    Ok(())
}

fn actor(w: &mut PacketWrapper, state: &ConnState, hop: Hop) -> Result<()> {
    w.passthrough::<VarInt64>()?;
    w.passthrough::<UVarInt64>()?;
    let kind = w.read::<Str>()?;
    let known = hop.actor_known(state, &kind);
    w.write::<Str>(if known { kind } else { BAT.into() });
    if !super::passenger::changes(hop) {
        return Ok(());
    }
    for _ in 0..10 {
        w.passthrough::<FloatLe>()?;
    }
    w.passthrough_each(|w| {
        w.passthrough::<Str>()?;
        w.passthrough::<Vec3>()?;
        Ok(())
    })?;
    super::passenger::tail(w, hop, false)
}

fn creative(w: &mut PacketWrapper, state: &mut ConnState, hop: Hop) -> Result<()> {
    let first = hop.from == state.server_protocol;
    let mut ids = if first {
        Default::default()
    } else {
        std::mem::take(&mut state.creative)
    };
    let mut convert = |w: &mut PacketWrapper, id: Option<u32>| -> Result<()> {
        let mut item = if hop.from < 2168 {
            w.read::<NetworkItemInstanceDescriptor>()?
        } else {
            w.read::<NetworkItemInstanceDescriptorV2168>()?
        };
        if let Some(index) = id {
            if first {
                if !ids.offered.insert(index) {
                    return Err(Error::Invalid("duplicate creative index"));
                }
                if item.aux_value == 0 {
                    match hop.source_name(state, item.network_id) {
                        Some(DIRT) => {
                            ids.dirt.get_or_insert(index);
                        }
                        Some(BAT_EGG) => {
                            ids.bat_egg.get_or_insert(index);
                        }
                        _ => {}
                    }
                }
            }
            if hop.item(state, &mut item)? {
                let fallback = if Some(item.network_id) == hop.target_id(state, BAT_EGG) {
                    BAT_EGG
                } else {
                    DIRT
                };
                ids.replaced.insert(index, fallback);
            }
        } else {
            hop.item(state, &mut item)?;
        }
        if hop.from < 2168 {
            w.write::<NetworkItemInstanceDescriptor>(item)
        } else {
            w.write::<NetworkItemInstanceDescriptorV2168>(item)
        }
        Ok(())
    };
    w.passthrough_each(|w| {
        if hop.from < 2168 {
            w.passthrough::<IntLe>()?;
        } else {
            w.passthrough::<Byte>()?;
        }
        w.passthrough::<Str>()?;
        convert(w, None)
    })?;
    w.passthrough_each(|w| {
        let id = w.passthrough::<UVarInt>()?;
        convert(w, Some(id))?;
        w.passthrough::<UVarInt>()?;
        Ok(())
    })?;
    state.creative = ids;
    Ok(())
}
