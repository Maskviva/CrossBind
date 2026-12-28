use std::collections::{HashMap, HashSet};

use crate::direction::Direction;
use crate::versions;

#[derive(Debug, Clone)]
pub struct ConnState {
    pub client_protocol: u32,
    pub server_protocol: u32,
    pub warned_unsupported: bool,
    pub notices: Vec<String>,
    pub(crate) registry_received: bool,
    pub(crate) projected: HashMap<u32, crate::item_remap::ProjectedItems>,
    pub(crate) server_actors: Option<HashSet<String>>,
    pub item_ids: HashMap<String, i32>,
    pub item_names: HashMap<i32, String>,
    pub(crate) creative: crate::item_remap::CreativeIds,
    reported_failures: HashSet<(Direction, u16)>,
    pub(crate) last_serverbound: Option<(u16, Vec<u8>, Option<Vec<u8>>)>,
}

impl ConnState {
    pub fn new(server_protocol: u32) -> ConnState {
        ConnState {
            client_protocol: 0,
            server_protocol,
            warned_unsupported: false,
            notices: Vec::new(),
            registry_received: false,
            projected: HashMap::new(),
            server_actors: None,
            item_ids: HashMap::new(),
            item_names: HashMap::new(),
            creative: Default::default(),
            reported_failures: HashSet::new(),
            last_serverbound: None,
        }
    }

    pub(crate) fn identify(&mut self, client: u32) {
        if self.client_protocol != client {
            *self = Self::new(self.server_protocol);
            self.client_protocol = client;
        }
    }

    pub(crate) fn swap_item_state(&mut self, other: &mut Self) {
        std::mem::swap(&mut self.item_ids, &mut other.item_ids);
        std::mem::swap(&mut self.item_names, &mut other.item_names);
        std::mem::swap(&mut self.registry_received, &mut other.registry_received);
        std::mem::swap(&mut self.projected, &mut other.projected);
        std::mem::swap(&mut self.creative, &mut other.creative);
    }

    pub fn first_failure(&mut self, direction: Direction, packet_id: u16) -> bool {
        self.reported_failures.insert((direction, packet_id))
    }

    pub fn is_identified(&self) -> bool {
        self.client_protocol != 0
    }

    pub fn is_native(&self) -> bool {
        self.client_protocol == self.server_protocol
    }

    pub fn is_supported(&self) -> bool {
        self.is_native()
            || (versions::is_translatable(self.client_protocol)
                && versions::is_translatable(self.server_protocol))
    }

    pub fn describe_client(&self) -> String {
        if self.is_identified() {
            versions::describe(self.client_protocol)
        } else {
            "unidentified client".to_owned()
        }
    }
}
