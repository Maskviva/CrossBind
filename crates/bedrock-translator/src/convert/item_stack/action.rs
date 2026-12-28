use super::descriptor::{recipe_ingredient, DESCRIPTOR_DEFAULT, DESCRIPTOR_INVALID};
use super::Request;
use bedrock_protocol::prelude::*;

pub(super) fn action(
    r: &mut Reader<'_>,
    w: &mut Writer,
    ctx: &Request<'_>,
) -> Result<ActionOutcome> {
    let modern = ctx.h.from >= 2168;
    let to_v2168 = ctx.h.to >= 2168;
    let mut id = if !modern {
        r.read_u8()? as u32
    } else {
        let variant = r.read_uvarint()?;
        r.read_u8()?;
        if variant > action_variant(ACTION_MAX + u32::from(ctx.h.from >= 2225)) {
            return Err(bad_action(variant));
        }
        action_id(variant)
    };
    if ctx.h.from >= 2225 && id >= 18 {
        if id == 18 {
            return Ok(ActionOutcome::Blocked);
        }
        id -= 1;
    }
    if id > ACTION_MAX {
        return Err(bad_action(id));
    }

    if id == ACTION_PLACE_IN_CONTAINER || id == ACTION_TAKE_OUT_CONTAINER {
        return Err(bad_action(id));
    }

    if to_v2168 {
        let shift = u32::from(ctx.h.to >= 2225 && id >= 18);
        w.write_uvarint(action_variant(id) + shift);
        w.write_u8((id + shift) as u8);
    } else {
        w.write_u8(id as u8);
    }

    match id {
        0 | 1 => {
            w.write_u8(r.read_u8()?);
            slot_info(r, w, modern, to_v2168)?;
            slot_info(r, w, modern, to_v2168)?;
        }
        2 => {
            slot_info(r, w, modern, to_v2168)?;
            slot_info(r, w, modern, to_v2168)?;
        }
        3 => {
            w.write_u8(r.read_u8()?);
            slot_info(r, w, modern, to_v2168)?;
            w.write_bool(r.read_bool()?);
        }
        4 | 5 => {
            w.write_u8(r.read_u8()?);
            slot_info(r, w, modern, to_v2168)?;
        }
        6 => w.write_u8(r.read_u8()?),
        9 | 18 => {}
        10 => {
            w.write_varint(r.read_varint()?);
            w.write_varint(r.read_varint()?);
        }
        11 => {
            w.write_varint(r.read_varint()?);
            w.write_varint(r.read_varint()?);
            net_id(r, w, modern, to_v2168)?;
        }
        12 | 14 => {
            let value = r.read_uvarint()?;
            w.write_uvarint(if id == 14 && ctx.h.to == ctx.s.server_protocol {
                ctx.s.creative.resolve(value)?
            } else {
                value
            });
            w.write_u8(r.read_u8()?);
        }
        13 => {
            w.write_varint(r.read_varint()?);
            w.write_u8(r.read_u8()?);
            let times = if !modern { Some(r.read_u8()?) } else { None };
            let count = r.read_count()?;
            if !to_v2168 {
                let num_u8 = u8::try_from(count).map_err(|_| {
                    Error::Invalid("CraftRecipeAuto ingredient count exceeds uint8")
                })?;
                w.write_u8(times.unwrap_or(num_u8));
            }
            w.write_count(count);
            for _ in 0..count {
                if !recipe_ingredient(r, w, ctx)? {
                    return Ok(ActionOutcome::Blocked);
                }
            }
        }
        15 => {
            w.write_uvarint(r.read_uvarint()?);
            w.write_i32_le(r.read_i32_le()?);
        }
        16 => {
            let recipe = if modern {
                r.read_i32_le()?
            } else {
                r.read_uvarint()? as i32
            };
            if to_v2168 {
                w.write_i32_le(recipe);
            } else {
                w.write_uvarint(recipe as u32);
            }
            w.write_u8(r.read_u8()?);
            w.write_varint(r.read_varint()?);
        }
        17 => {
            let pattern = Str::read(r)?;
            Str::write(w, &pattern);
            w.write_u8(r.read_u8()?);
        }
        19 => {
            let items = r.read_count()?;
            w.write_count(items);
            for _ in 0..items {
                if !result_item(r, w, ctx)? {
                    return Ok(ActionOutcome::Blocked);
                }
            }
            w.write_u8(r.read_u8()?);
        }
        other => return Err(bad_action(other)),
    }

    Ok(ActionOutcome::Written)
}

#[derive(Debug, PartialEq)]
pub(super) enum ActionOutcome {
    Written,
    Blocked,
}

pub(super) fn action_variant(id: u32) -> u32 {
    if id > ACTION_TAKE_OUT_CONTAINER {
        id - 2
    } else {
        id
    }
}

pub(super) fn action_id(variant: u32) -> u32 {
    if variant >= ACTION_PLACE_IN_CONTAINER {
        variant + 2
    } else {
        variant
    }
}

fn bad_action(value: u32) -> Error {
    Error::BadDiscriminant {
        what: "stack request action",
        value: value as i64,
    }
}

pub(super) fn full_container_name(r: &mut Reader<'_>, w: &mut Writer) -> Result<()> {
    w.write_u8(r.read_u8()?);
    let dynamic = Optional::<UIntLe>::read(r)?;
    Optional::<UIntLe>::write(w, &dynamic);
    Ok(())
}

fn slot_info(r: &mut Reader<'_>, w: &mut Writer, modern: bool, to_modern: bool) -> Result<()> {
    full_container_name(r, w)?;
    w.write_u8(r.read_u8()?);
    net_id(r, w, modern, to_modern)
}

fn net_id(r: &mut Reader<'_>, w: &mut Writer, modern: bool, to_modern: bool) -> Result<()> {
    let id = if modern {
        r.read_i32_le()?
    } else {
        r.read_varint()?
    };
    if to_modern {
        w.write_i32_le(id);
    } else {
        w.write_varint(id);
    }
    Ok(())
}

fn result_item(r: &mut Reader<'_>, w: &mut Writer, ctx: &Request<'_>) -> Result<bool> {
    let h = ctx.h;
    let mut absent = None;
    let mut item = if h.from < 2168 {
        NetworkItemInstanceDescriptor::read(r)?
    } else {
        let variant = r.read_uvarint()?;
        r.read_u8()?;
        let (network_id, aux_value) = match variant {
            DESCRIPTOR_DEFAULT => {
                let name = Str::read(r)?;
                let aux = r.read_varint()? as u32;
                let id = if let Some(&id) = ctx.s.names_for(h.from).get(&name) {
                    id
                } else if h.source().items.id(&name).is_some() {
                    absent = Some(name);
                    0
                } else {
                    return Ok(false);
                };
                (id, aux)
            }
            DESCRIPTOR_INVALID => (0, 0),
            _ => return Ok(false),
        };
        let count = r.read_u16_le()?;
        let block_runtime_id = r.read_uvarint()? as i32;
        let len = r.read_count()?;
        Item {
            network_id,
            aux_value,
            count,
            block_runtime_id,
            user_data: r.read_bytes(len)?.to_vec(),
            ..Default::default()
        }
    };
    let converted = if let Some(name) = absent {
        h.named_item(ctx.s, &mut item, Some(&name))
    } else {
        h.item(ctx.s, &mut item)
    };
    if converted.is_err() {
        return Ok(false);
    }
    if h.to < 2168 {
        NetworkItemInstanceDescriptor::write(w, &item);
    } else {
        let variant = if item.is_air() {
            DESCRIPTOR_INVALID
        } else {
            DESCRIPTOR_DEFAULT
        };
        w.write_uvarint(variant);
        w.write_u8(variant as u8);
        if variant == DESCRIPTOR_DEFAULT {
            let Some(name) = h.target_name(ctx.s, item.network_id) else {
                return Ok(false);
            };
            w.write_string(name);
            w.write_varint(item.aux_value as i32);
        }
        w.write_u16_le(item.count);
        w.write_uvarint(item.block_runtime_id as u32);
        w.write_count(item.user_data.len());
        w.write_bytes(&item.user_data);
    }
    Ok(true)
}

pub(super) fn write_stack_u16(w: &mut Writer, stack: i32) -> Result<()> {
    let clamped = if stack < 0 {
        0u16
    } else {
        u16::try_from(stack)
            .map_err(|_| Error::Invalid("recipe ingredient stack_size exceeds uint16"))?
    };
    w.write_u16_le(clamped);
    Ok(())
}

pub(super) const ACTION_PLACE_IN_CONTAINER: u32 = 7;

pub(super) const ACTION_TAKE_OUT_CONTAINER: u32 = 8;

pub(super) const ACTION_MAX: u32 = 19;

pub(super) fn read_double_optional_from(r: &mut Reader<'_>) -> Result<bool> {
    if !r.read_bool()? {
        return Ok(false);
    }
    r.read_bool()
}
