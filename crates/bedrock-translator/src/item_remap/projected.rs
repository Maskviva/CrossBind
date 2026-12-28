use crate::ConnState;
use bedrock_protocol::catalog::Catalog;
use bedrock_protocol::{Error, Result};
use std::collections::HashMap;

#[derive(Clone, Debug, Default)]
pub(crate) struct ProjectedItems {
    pub by_name: HashMap<String, i32>,
    pub by_id: HashMap<i32, String>,
}

pub(crate) fn addon(name: &str) -> bool {
    name.split_once(':').is_some_and(|(namespace, key)| {
        !namespace.is_empty() && namespace != "minecraft" && !key.is_empty() && !key.contains(':')
    })
}

impl ConnState {
    pub(crate) fn supports_addons(&self) -> bool {
        self.server_protocol >= 2168 && self.client_protocol >= 2168
    }

    pub(crate) fn names_for(&self, protocol: u32) -> &HashMap<String, i32> {
        if self.registry_received && protocol == self.server_protocol {
            return &self.item_ids;
        }
        self.projected.get(&protocol).map_or_else(
            || {
                bedrock_protocol::catalog::get(protocol)
                    .unwrap()
                    .items
                    .by_name()
            },
            |table| &table.by_name,
        )
    }

    pub(crate) fn ids_for(&self, protocol: u32) -> &HashMap<i32, String> {
        if self.registry_received && protocol == self.server_protocol {
            return &self.item_names;
        }
        self.projected.get(&protocol).map_or_else(
            || {
                bedrock_protocol::catalog::get(protocol)
                    .unwrap()
                    .items
                    .by_id()
            },
            |table| &table.by_id,
        )
    }
}

impl ProjectedItems {
    fn insert(&mut self, name: &str, id: i32) -> Result<()> {
        if id == 0
            || self.by_id.insert(id, name.into()).is_some()
            || self.by_name.insert(name.into(), id).is_some()
        {
            return Err(Error::Invalid("ambiguous projected item registry"));
        }
        Ok(())
    }

    pub fn project(target: &Catalog, rows: &[(&str, i32)]) -> Result<Self> {
        let mut table = Self::default();
        for &(name, id) in rows {
            if addon(name) {
                table.insert(name, id)?;
            }
        }
        let mut displaced = Vec::new();
        for &(name, source) in rows {
            if let Some(id) = target.items.id(name) {
                if table.by_id.contains_key(&id) {
                    displaced.push((name, source));
                } else {
                    table.insert(name, id)?;
                }
            }
        }
        displaced.sort_unstable();
        let mut next = target.items.by_id().keys().max().copied().unwrap_or(0) + 1;
        for (name, source) in displaced {
            let id = if !table.by_id.contains_key(&source) && target.items.name(source).is_none() {
                source
            } else {
                while table.by_id.contains_key(&next) {
                    next += 1;
                }
                if next > i32::from(i16::MAX) {
                    return Err(Error::Invalid("item registry has no free runtime id"));
                }
                next
            };
            table.insert(name, id)?;
        }
        Ok(table)
    }
}
