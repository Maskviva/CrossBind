use crate::connection::ConnState;
use crate::diag;
use crate::item_remap::{addon, Hop, ProjectedItems};
use crate::PacketWrapper;
use bedrock_protocol::prelude::*;
use std::collections::{HashMap, HashSet};

#[cfg(test)]
pub(crate) fn cache_item_registry(w: &mut PacketWrapper, state: &mut ConnState) -> Result<()> {
    registry(
        w,
        state,
        Hop {
            from: state.server_protocol,
            to: state.client_protocol,
            direction: crate::Direction::Clientbound,
        },
    )
}

pub(crate) fn registry(w: &mut PacketWrapper, state: &mut ConnState, hop: Hop) -> Result<()> {
    let body = w.reader().read_remaining();

    let first = hop.from == state.server_protocol;
    let probe = if first && diag::enabled() {
        item_probe_names()
    } else {
        Vec::new()
    };
    let mut probe_lines: Vec<String> = Vec::new();
    let mut component_based = 0usize;
    let mut by_version = [0usize; 4];
    let mut collisions: Vec<String> = Vec::new();
    let mut collision_count = 0usize;
    let dump_path = if first { item_dump_path() } else { None };
    let mut dump_rows: Vec<String> = Vec::new();

    let mut r = Reader::new(body);
    let count = r.read_count()?;
    if count == 0 || count > 65535 {
        return Err(Error::Invalid("invalid registry size"));
    }
    let mut names = HashMap::with_capacity(count);
    let mut ids = HashMap::with_capacity(count);
    let target = bedrock_protocol::catalog::get(hop.to);
    let mut rows = Vec::with_capacity(count);
    let mut custom = 0;

    for _ in 0..count {
        let name = Str::read(&mut r)?;
        let network_id = r.read_i16_le()? as i32;
        if network_id == 0 || name.is_empty() {
            return Err(Error::Invalid("invalid item registry entry"));
        }
        let start = r.position();
        let is_component_based = r.read_bool()?;
        let item_version = r.read_varint()?;
        let component = NamedCompoundTag::read(&mut r)?;
        let nbt_len = component.len();

        if is_component_based {
            component_based += 1;
        }
        by_version[match item_version {
            0 => 0,
            1 => 1,
            2 => 2,
            _ => 3,
        }] += 1;

        if probe.iter().any(|p| p == &name) {
            probe_lines.push(format!(
                "item probe: {name} present id={network_id} component_based={is_component_based} \
                 item_version={} component_nbt={nbt_len} B",
                item_version_label(item_version)
            ));
        }

        if dump_path.is_some() {
            dump_rows.push(format!(
                "{name}\t{network_id}\t{is_component_based}\t{}\t{nbt_len}",
                item_version_label(item_version)
            ));
        }

        if target.is_some_and(|t| t.items.id(&name).is_some() && !hop.missing_actor(state, &name)) {
            rows.push((name.clone(), network_id, r.bytes_from(start)));
        } else if state.supports_addons() && addon(&name) {
            custom += 1;
            rows.push((name.clone(), network_id, r.bytes_from(start)));
        }
        if !first {
            continue;
        }
        let displaced_name = ids.insert(network_id, name.clone());
        let displaced_id = names.insert(name.clone(), network_id);
        if let Some(prev) = displaced_name {
            collision_count += 1;
            if collisions.len() < COLLISION_SAMPLE_LIMIT {
                collisions.push(format!("id {network_id} claimed by both {prev} and {name}"));
            }
        }
        if let Some(prev_id) = displaced_id {
            collision_count += 1;
            if collisions.len() < COLLISION_SAMPLE_LIMIT {
                collisions.push(format!(
                    "{name} listed twice, as id {prev_id} and id {network_id}"
                ));
            }
        }
    }
    let leftover = r.remaining();
    if leftover != 0 {
        state.notices.push(format!(
            "WARNING: item registry has {leftover} trailing bytes after {count} entries; \
             discarding registry"
        ));
    }

    if collision_count != 0 {
        state.notices.push(format!(
            "WARNING: the server's item registry has {collision_count} name/id collisions; \
             discarding registry{}",
            if diag::enabled() {
                format!(" ({})", collisions.join("; "))
            } else {
                String::new()
            }
        ));
    }

    if !probe.is_empty() {
        let missing: Vec<&str> = probe
            .iter()
            .filter(|p| !names.contains_key(p.as_str()))
            .map(String::as_str)
            .collect();
        state.notices.extend(probe_lines);
        if !missing.is_empty() {
            state.notices.push(format!(
                "item probe: {} of {} probed names are absent from the registry the \
                 server sent: {}",
                missing.len(),
                probe.len(),
                missing.join(", ")
            ));
        }
    }

    if let Some(path) = dump_path {
        let mut contents =
            String::from("name\tid\tcomponent_based\titem_version\tcomponent_nbt_bytes\n");
        for row in &dump_rows {
            contents.push_str(row);
            contents.push('\n');
        }
        match std::fs::write(&path, contents) {
            Ok(()) => state
                .notices
                .push(format!("item registry: dumped {count} entries to {path}")),
            Err(e) => state.notices.push(format!(
                "item registry: could not write dump to {path}: {e}"
            )),
        }
    }

    if collision_count != 0 || leftover != 0 {
        return Err(Error::Invalid("ambiguous item registry"));
    }
    let mut projected = None;
    if let Some(target) = target {
        if rows.is_empty() {
            return Err(Error::Invalid("no translatable registry entries"));
        }
        if custom != 0 {
            let keys = rows
                .iter()
                .map(|(name, id, _)| (name.as_str(), *id))
                .collect::<Vec<_>>();
            projected = Some(ProjectedItems::project(target, &keys)?);
        }
        let mapped = projected
            .as_ref()
            .map_or_else(|| target.items.by_name(), |t| &t.by_name);
        let mut seen = HashSet::with_capacity(rows.len());
        let out = w.writer();
        out.write_count(rows.len());
        for (name, _, data) in &rows {
            let id = mapped
                .get(name)
                .ok_or(Error::Invalid("missing projected item"))?;
            if !seen.insert(*id) {
                return Err(Error::Invalid("duplicate target item id"));
            }
            out.write_string(name);
            out.write_i16_le(*id as i16);
            out.write_bytes(data);
        }
        if diag::enabled() {
            state.notices.push(format!(
                "item registry {} -> {}: {count} -> {}, add-ons kept={custom}",
                hop.from,
                hop.to,
                rows.len()
            ));
        }
    } else {
        w.writer().write_bytes(body);
    }
    if first && diag::enabled() {
        state.notices.push(format!(
            "item registry cached: {count} entries ({component_based} component-based; \
             item_version legacy={} data_driven={} none={} other={})",
            by_version[0], by_version[1], by_version[2], by_version[3]
        ));
    }

    if first {
        state.projected.clear();
        state.registry_received = true;
        state.item_ids = names;
        state.item_names = ids;
        state.creative = Default::default();
    }
    if let Some(table) = projected {
        state.projected.insert(hop.to, table);
    }
    Ok(())
}

fn item_probe_names() -> Vec<String> {
    let raw = std::env::var("CROSSBIND_ITEM_PROBE").unwrap_or_default();
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("off") || trimmed.eq_ignore_ascii_case("none") {
        return Vec::new();
    }
    let list = if trimmed.is_empty() {
        ITEM_PROBE_DEFAULT
    } else {
        trimmed
    };
    list.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

fn item_version_label(v: i32) -> &'static str {
    match v {
        0 => "LEGACY",
        1 => "DATA_DRIVEN",
        2 => "NONE",
        _ => "unknown",
    }
}

fn item_dump_path() -> Option<String> {
    std::env::var("CROSSBIND_ITEM_DUMP")
        .ok()
        .filter(|s| !s.trim().is_empty())
}

const ITEM_PROBE_DEFAULT: &str = concat!(
    "minecraft:netherite_ingot,",
    "minecraft:netherite_sword,",
    "minecraft:netherite_pickaxe,",
    "minecraft:netherite_shovel,",
    "minecraft:netherite_hoe,",
    "minecraft:netherite_helmet,",
    "minecraft:netherite_chestplate,",
    "minecraft:netherite_leggings,",
    "minecraft:netherite_boots,",
    "minecraft:warped_door,",
    "minecraft:warped_sign,",
    "minecraft:netherite_axe,",
    "minecraft:crimson_door,",
    "minecraft:crimson_sign,",
    "minecraft:netherite_block,",
    "minecraft:netherite_scrap"
);

const COLLISION_SAMPLE_LIMIT: usize = 8;
