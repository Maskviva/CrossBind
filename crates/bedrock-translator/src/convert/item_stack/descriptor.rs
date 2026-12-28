use super::action::write_stack_u16;
use super::Request;
use bedrock_protocol::prelude::*;

pub(super) fn recipe_ingredient(
    r: &mut Reader<'_>,
    w: &mut Writer,
    ctx: &Request<'_>,
) -> Result<bool> {
    let modern = ctx.h.from >= 2168;
    if modern == (ctx.h.to >= 2168) {
        return same_layout(r, w, ctx, modern);
    }
    if !modern {
        let internal_type = r.read_u8()?;
        match internal_type {
            INTERNAL_TYPE_INVALID => {
                let stack = r.read_varint()?;
                write_selector(w, RECIPE_DESC_EMPTY);
                write_stack_u16(w, stack)?;
            }
            INTERNAL_TYPE_DEFAULT => {
                let id = i32::from(r.read_i16_le()?);
                let aux = if id != 0 {
                    i32::from(r.read_i16_le()?)
                } else {
                    0
                };
                let stack = r.read_varint()?;
                if id == 0 {
                    write_selector(w, RECIPE_DESC_EMPTY);
                } else {
                    let Some(name) = ctx.name(id) else {
                        return Ok(false);
                    };
                    write_selector(w, RECIPE_DESC_ITEM_NAME);
                    w.write_string(name);
                    w.write_varint(aux);
                }
                write_stack_u16(w, stack)?;
            }
            INTERNAL_TYPE_MOLANG => {
                let expression = Str::read(r)?;
                let version = i16::from(r.read_u8()?);
                let stack = r.read_varint()?;
                write_selector(w, RECIPE_DESC_MOLANG);
                Str::write(w, &expression);
                w.write_i16_le(version);
                write_stack_u16(w, stack)?;
            }
            INTERNAL_TYPE_ITEM_TAG => {
                let tag = Str::read(r)?;
                let stack = r.read_varint()?;
                write_selector(w, RECIPE_DESC_ITEM_TAG);
                Str::write(w, &tag);
                write_stack_u16(w, stack)?;
            }
            INTERNAL_TYPE_DEFERRED => {
                let name = Str::read(r)?;
                let aux = i32::from(r.read_i16_le()?);
                let stack = r.read_varint()?;
                write_selector(w, RECIPE_DESC_ITEM_NAME);
                Str::write(w, &name);
                w.write_varint(aux);
                write_stack_u16(w, stack)?;
            }
            INTERNAL_TYPE_COMPLEX_ALIAS => {
                let name = Str::read(r)?;
                let stack = r.read_varint()?;
                write_selector(w, RECIPE_DESC_ITEM_NAME);
                Str::write(w, &name);
                w.write_varint(0);
                write_stack_u16(w, stack)?;
            }
            other => {
                return Err(Error::BadDiscriminant {
                    what: "item descriptor internal type",
                    value: i64::from(other),
                });
            }
        }
    } else {
        let dt = read_selector(r)?;
        match dt {
            RECIPE_DESC_EMPTY => {
                let stack = r.read_u16_le()?;
                w.write_u8(INTERNAL_TYPE_INVALID);
                w.write_varint(i32::from(stack));
            }
            RECIPE_DESC_ITEM_NAME => {
                let full_name = Str::read(r)?;
                let aux = r.read_varint()?;
                let stack = r.read_u16_le()?;
                match ctx.id(&full_name) {
                    Some(0) => {
                        w.write_u8(INTERNAL_TYPE_INVALID);
                    }
                    Some(id) => {
                        let id16 = i16::try_from(id)
                            .map_err(|_| Error::Invalid("item registry id exceeds i16 range"))?;
                        w.write_u8(INTERNAL_TYPE_DEFAULT);
                        w.write_i16_le(id16);
                        let aux16 = i16::try_from(aux).unwrap_or(0);
                        w.write_i16_le(aux16);
                    }
                    None => {
                        return Ok(false);
                    }
                }
                w.write_varint(i32::from(stack));
            }
            RECIPE_DESC_MOLANG => {
                let expression = Str::read(r)?;
                let version = r.read_i16_le()?;
                let stack = r.read_u16_le()?;
                let version_u8 = u8::try_from(version)
                    .map_err(|_| Error::Invalid("molang version exceeds u8 range"))?;
                w.write_u8(INTERNAL_TYPE_MOLANG);
                Str::write(w, &expression);
                w.write_u8(version_u8);
                w.write_varint(i32::from(stack));
            }
            RECIPE_DESC_ITEM_TAG => {
                let tag = Str::read(r)?;
                let stack = r.read_u16_le()?;
                w.write_u8(INTERNAL_TYPE_ITEM_TAG);
                Str::write(w, &tag);
                w.write_varint(i32::from(stack));
            }
            other => {
                return Err(Error::BadDiscriminant {
                    what: "recipe ingredient descriptor variant",
                    value: i64::from(other),
                });
            }
        }
    }
    Ok(true)
}

const RECIPE_DESC_EMPTY: u8 = 0;

pub(super) const RECIPE_DESC_ITEM_NAME: u8 = 1;

pub(super) const RECIPE_DESC_MOLANG: u8 = 2;

const RECIPE_DESC_ITEM_TAG: u8 = 3;

pub(super) const INTERNAL_TYPE_INVALID: u8 = 0;

pub(super) const INTERNAL_TYPE_DEFAULT: u8 = 1;

pub(super) const INTERNAL_TYPE_MOLANG: u8 = 2;

const INTERNAL_TYPE_ITEM_TAG: u8 = 3;

const INTERNAL_TYPE_DEFERRED: u8 = 4;

pub(super) const INTERNAL_TYPE_COMPLEX_ALIAS: u8 = 5;

pub(super) const DESCRIPTOR_INVALID: u32 = 0;

pub(super) const DESCRIPTOR_DEFAULT: u32 = 1;

fn same_layout(
    r: &mut Reader<'_>,
    w: &mut Writer,
    ctx: &Request<'_>,
    modern: bool,
) -> Result<bool> {
    let tag = if modern {
        read_selector(r)?
    } else {
        r.read_u8()?
    };
    if modern {
        write_selector(w, tag);
    } else {
        w.write_u8(tag);
    }
    match tag {
        0 => {}
        1 if modern => {
            let name = r.read_string()?;
            if ctx.id(&name).is_none() {
                return Ok(false);
            }
            w.write_string(&name);
            w.write_varint(r.read_varint()?);
        }
        1 => {
            let old = r.read_i16_le()? as i32;
            if old == 0 {
                w.write_i16_le(0);
            } else {
                let Some(next) = ctx.name(old).and_then(|v| ctx.id(v)) else {
                    return Ok(false);
                };
                w.write_i16_le(next as i16);
                w.write_i16_le(r.read_i16_le()?);
            }
        }
        2 => {
            w.write_string(&r.read_string()?);
            if modern {
                w.write_i16_le(r.read_i16_le()?);
            } else {
                w.write_u8(r.read_u8()?);
            }
        }
        3 => w.write_string(&r.read_string()?),
        4 if !modern => {
            w.write_string(&r.read_string()?);
            w.write_i16_le(r.read_i16_le()?);
        }
        5 if !modern => w.write_string(&r.read_string()?),
        _ => return Ok(false),
    }
    if modern {
        w.write_u16_le(r.read_u16_le()?);
    } else {
        w.write_varint(r.read_varint()?);
    }
    Ok(true)
}

fn write_selector(w: &mut Writer, tag: u8) {
    w.write_uvarint(tag.into());
    w.write_u8(tag);
}
fn read_selector(r: &mut Reader<'_>) -> Result<u8> {
    let id = r.read_uvarint()?;
    let tag = r.read_u8()?;
    if id != u32::from(tag) {
        return Err(Error::Invalid("stack descriptor selectors disagree"));
    }
    Ok(tag)
}
