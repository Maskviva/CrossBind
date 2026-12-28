mod projected;
use crate::{ConnState, Direction};
use bedrock_protocol::catalog::{get, Catalog};
use bedrock_protocol::prelude::*;
pub(crate) use projected::{addon, ProjectedItems};
use std::collections::{HashMap, HashSet};

#[cfg(test)]
mod tests;

pub(crate) const DIRT: &str = "minecraft:dirt";
pub(crate) const BAT_EGG: &str = "minecraft:bat_spawn_egg";
pub(crate) const BAT: &str = "minecraft:bat";

#[derive(Default, Debug, Clone)]
pub(crate) struct CreativeIds {
    pub dirt: Option<u32>,
    pub bat_egg: Option<u32>,
    pub offered: HashSet<u32>,
    pub replaced: HashMap<u32, &'static str>,
}

impl CreativeIds {
    pub fn resolve(&self, id: u32) -> Result<u32> {
        match self.replaced.get(&id).copied() {
            Some(BAT_EGG) => self
                .bat_egg
                .ok_or(Error::Invalid("server creative catalog has no bat egg")),
            None if self.offered.contains(&id) => Ok(id),
            _ => self
                .dirt
                .ok_or(Error::Invalid("server creative catalog has no dirt")),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Hop {
    pub from: u32,
    pub to: u32,
    pub direction: Direction,
}

impl Hop {
    pub fn source(self) -> &'static Catalog {
        get(self.from).unwrap()
    }
    pub fn target(self) -> &'static Catalog {
        get(self.to).unwrap()
    }

    pub fn source_name(self, state: &ConnState, id: i32) -> Option<&str> {
        state.ids_for(self.from).get(&id).map(String::as_str)
    }

    pub fn target_id(self, state: &ConnState, name: &str) -> Option<i32> {
        state.names_for(self.to).get(name).copied()
    }

    pub fn target_name(self, state: &ConnState, id: i32) -> Option<&str> {
        state.ids_for(self.to).get(&id).map(String::as_str)
    }

    pub fn actor_known(self, state: &ConnState, kind: &str) -> bool {
        if self.direction == Direction::Serverbound && self.to == state.server_protocol {
            if let Some(actors) = &state.server_actors {
                return actors.contains(kind);
            }
        }
        self.target().actors.contains(kind)
            || (state.supports_addons()
                && addon(kind)
                && state
                    .server_actors
                    .as_ref()
                    .is_some_and(|a| a.contains(kind)))
    }

    pub fn missing_actor(self, state: &ConnState, name: &str) -> bool {
        let Some(kind) = name.strip_suffix("_spawn_egg") else {
            return false;
        };
        let kind = match kind {
            "minecraft:evoker" => "minecraft:evocation_illager",
            "minecraft:tropical_fish" => "minecraft:tropicalfish",
            kind => kind,
        };
        self.source().actors.contains(kind) && !self.actor_known(state, kind)
    }

    pub fn item(self, state: &ConnState, item: &mut Item) -> Result<bool> {
        if item.is_air() {
            return Ok(false);
        }
        let name = if item.network_id == 0 {
            self.source()
                .default_block_name(item.block_runtime_id as u32)
        } else {
            self.source_name(state, item.network_id)
        };
        self.named_item(state, item, name)
    }

    pub fn named_item(
        self,
        state: &ConnState,
        item: &mut Item,
        name: Option<&str>,
    ) -> Result<bool> {
        let target = self.target();
        let block = self
            .source()
            .default_block_name(item.block_runtime_id as u32);
        let bat = name.is_some_and(|name| self.missing_actor(state, name));
        if let Some(id) = name
            .filter(|_| !bat)
            .and_then(|name| self.target_id(state, name))
        {
            item.network_id = id;
            if let Some(runtime) = block.and_then(|key| target.blocks.get(key)) {
                item.block_runtime_id = *runtime as i32;
            }
            return Ok(false);
        }
        let fallback = if bat { BAT_EGG } else { DIRT };
        item.network_id = self
            .target_id(state, fallback)
            .ok_or(Error::Invalid("destination has no fallback item"))?;
        item.block_runtime_id = if bat { 0 } else { target.blocks[DIRT] as i32 };
        item.aux_value = 0;
        item.user_data = vec![0; 10];
        Ok(true)
    }
}
