use crate::item_remap::{Hop, DIRT};
use crate::PacketWrapper;
use bedrock_protocol::prelude::*;

pub(crate) fn update_block(w: &mut PacketWrapper, hop: Hop) -> Result<()> {
    let pos = if hop.from >= 944 {
        w.read::<BlockPos>()?
    } else {
        w.read::<NetworkBlockPos>()?
    };
    if hop.to >= 944 {
        w.write::<BlockPos>(pos);
    } else {
        w.write::<NetworkBlockPos>(pos);
    }
    let runtime = w.read::<UVarInt>()?;
    let mapped = match hop.source().default_block_name(runtime) {
        Some(key) => hop
            .target()
            .blocks
            .get(key)
            .copied()
            .unwrap_or(hop.target().blocks[DIRT]),
        None => runtime,
    };
    w.write::<UVarInt>(mapped);
    Ok(())
}

pub(crate) fn header(w: &mut PacketWrapper) -> Result<()> {
    w.passthrough::<VarInt64>()?;
    w.passthrough::<UVarInt64>()?;
    w.passthrough::<VarInt>()?;
    w.passthrough::<Vec3>()?;
    w.passthrough::<Vec2>()?;
    Ok(())
}

fn ids(r: &mut Reader<'_>) -> Result<[String; 4]> {
    let [server, world, scenario, owner] = [
        r.read_string()?,
        r.read_string()?,
        r.read_string()?,
        r.read_string()?,
    ];
    Ok([server, scenario, world, owner])
}

fn before_checksum(r: &mut Reader<'_>) -> Result<()> {
    for _ in 0..3 {
        r.read_string()?;
    }
    r.read_bool()?;
    r.read_varint()?;
    r.read_bool()?;
    r.read_i64_le()?;
    r.read_varint()?;
    for _ in 0..r.read_count()? {
        r.read_string()?;
        NamedCompoundTag::read(r)?;
    }
    r.read_string()?;
    r.read_bool()?;
    r.read_string()?;
    NamedCompoundTag::read(r)?;
    Ok(())
}

pub(crate) fn body(r: &mut Reader<'_>) -> Result<()> {
    before_checksum(r)?;
    r.skip(8 + 16 + 3)
}

pub(crate) fn translated_body(w: &mut PacketWrapper) -> Result<()> {
    let r = w.reader();
    let start = r.position();
    r.read_varint()?;
    r.read_bool()?;
    before_checksum(r)?;
    let fields = r.bytes_from(start);
    r.skip(8)?;
    let tail = r.read_bytes(16 + 3)?;
    let out = w.writer();
    out.write_bytes(fields);
    out.write_i64_le(0);
    out.write_bytes(tail);
    Ok(())
}

pub(crate) fn relocate_ids(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    header(w)?;
    w.passthrough::<LevelSettingsV924>()?;
    if newer {
        let values = ids(w.reader())?;
        let r = w.reader();
        let start = r.position();
        body(r)?;
        let data = r.bytes_from(start);
        w.writer().write_bytes(data);
        w.write::<Bool>(false);
        for value in values {
            w.write::<Str>(value);
        }
    } else {
        let r = w.reader();
        let start = r.position();
        body(r)?;
        let data = r.bytes_from(start);
        if r.read_bool()? && r.read_bool()? {
            for _ in 0..6 {
                r.read_string()?;
            }
        }
        for value in ids(r)? {
            w.write::<Str>(value);
        }
        w.writer().write_bytes(data);
    }
    if w.has_remaining() {
        return Err(Error::Invalid("trailing world identifiers"));
    }
    Ok(())
}

pub(crate) fn tick_death(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    let n = w
        .remaining()
        .checked_sub(if newer { 2 } else { 1 })
        .ok_or(Error::Invalid("truncated StartGame"))?;
    let data = w.reader().read_bytes(n)?;
    w.writer().write_bytes(data);
    if newer {
        w.read::<Bool>()?;
    } else {
        w.write::<Bool>(false);
    }
    w.passthrough::<Bool>()?;
    Ok(())
}

pub(crate) fn world_settings(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    header(w)?;
    if newer {
        let mut settings = w.read::<LevelSettingsV924>()?;
        if settings.override_force_experimental == Some(false) {
            settings.override_force_experimental = None;
        }
        w.write::<LevelSettingsV944>(settings);
    } else {
        w.map::<LevelSettingsV944, LevelSettingsV924>()?;
    }
    let r = w.reader();
    let start = r.position();
    body(r)?;
    let data = r.bytes_from(start);
    if r.read_bool()? {
        if newer {
            if r.read_bool()? {
                for _ in 0..6 {
                    r.read_string()?;
                }
            }
        } else {
            if r.read_bool()? {
                r.skip(16)?;
                r.read_string()?;
                r.skip(16)?;
                r.read_string()?;
                r.read_string()?;
                r.skip(32)?;
                r.read_string()?;
            }
            for _ in 0..2 {
                if r.read_bool()? {
                    r.read_string()?;
                    r.read_string()?;
                }
            }
        }
    }
    w.writer().write_bytes(data);
    w.write::<Bool>(false);
    Ok(())
}
