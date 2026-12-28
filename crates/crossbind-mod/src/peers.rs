use bedrock_translator::ConnState;
#[cfg(not(feature = "client"))]
use bedrock_translator::{packet_ids::ids, translate, Direction, Outcome, Registry, Translation};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub struct Peers {
    server: u32,
    local: u32,
    map: Mutex<HashMap<u64, Arc<Mutex<Peer>>>>,
}

pub struct Peer {
    pub state: ConnState,
    #[cfg(not(feature = "client"))]
    phase: Phase,
    #[cfg(not(feature = "client"))]
    startup: Startup,
}

impl Peers {
    pub fn new(server: u32, local: u32) -> Self {
        Self {
            server,
            local,
            map: Mutex::default(),
        }
    }

    pub fn get(&self, id: u64) -> Arc<Mutex<Peer>> {
        self.map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(id)
            .or_insert_with(|| {
                let mut state = ConnState::new(self.server);
                if cfg!(feature = "client") {
                    state.client_protocol = self.local;
                }
                Arc::new(Mutex::new(Peer {
                    state,
                    #[cfg(not(feature = "client"))]
                    phase: Phase::New,
                    #[cfg(not(feature = "client"))]
                    startup: Startup::default(),
                }))
            })
            .clone()
    }

    pub fn clear(&self, id: u64) {
        self.map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&id);
    }
}

#[cfg(not(feature = "client"))]
#[derive(Clone, Copy, Eq, PartialEq)]
enum Phase {
    New,
    Requested,
    Settings,
    Login,
    World,
    Playing,
}

#[cfg(not(feature = "client"))]
#[derive(Default)]
struct Startup {
    stack: bool,
    items: bool,
    actors: bool,
    radius: bool,
    early_inventory: u32,
}

#[cfg(not(feature = "client"))]
impl Peer {
    pub fn negotiate(&mut self, registry: &Registry, id: u16, client: u32) -> Option<u32> {
        if registry.server_protocol() != super::routes::PIER_SERVER
            || client == registry.server_protocol()
            || registry.chain(client)?.is_empty()
        {
            return None;
        }
        let next = match (self.phase, id) {
            (Phase::New, ids::REQUEST_NETWORK_SETTINGS) if !self.state.is_identified() => {
                Phase::Requested
            }
            (Phase::Settings, ids::LOGIN) if self.state.client_protocol == client => Phase::Login,
            _ => return None,
        };
        let result = translate(
            registry,
            &mut self.state,
            Direction::Serverbound,
            id,
            &client.to_be_bytes(),
        );
        match result.outcome {
            Outcome::Rewritten(bytes) if bytes == self.state.server_protocol.to_be_bytes() => {
                self.phase = next;
                Some(self.state.server_protocol)
            }
            _ => None,
        }
    }

    pub fn packet(
        &mut self,
        registry: &Registry,
        direction: Direction,
        id: u16,
        body: &[u8],
    ) -> Translation {
        if direction == Direction::Clientbound
            && self.phase == Phase::Login
            && self.startup.stack
            && !self.startup.items
            && matches!(id, ids::INVENTORY_SLOT | ids::INVENTORY_TRANSACTION)
        {
            self.startup.early_inventory = self.startup.early_inventory.saturating_add(1);
            let mut notices = Vec::new();
            if self.startup.early_inventory == 1 {
                notices.push(format!("native {}: filtering inventory deltas before StartGame; waiting for full inventory", self.state.client_protocol));
            }
            return Translation {
                outcome: Outcome::Drop,
                filtered: true,
                notices,
            };
        }
        let mut result = translate(registry, &mut self.state, direction, id, body);
        let event = match direction {
            Direction::Clientbound => self.observe(id, body, &result.outcome),
            Direction::Serverbound
                if self.phase == Phase::World && result.outcome != Outcome::Drop =>
            {
                let client = self.state.client_protocol;
                match id {
                    ids::REQUEST_CHUNK_RADIUS if !self.startup.radius => {
                        self.startup.radius = true;
                        Some(format!("native {client}: received RequestChunkRadius"))
                    }
                    ids::SET_LOCAL_PLAYER_AS_INIT => {
                        self.phase = Phase::Playing;
                        Some(format!(
                            "native {client}: received SetLocalPlayerAsInitialized"
                        ))
                    }
                    _ => None,
                }
            }
            _ => None,
        };
        if let Some(event) = event {
            result.notices.push(event);
        }
        result
    }

    fn observe(&mut self, id: u16, body: &[u8], outcome: &Outcome) -> Option<String> {
        if self.phase == Phase::Playing {
            return None;
        }
        let client = self.state.client_protocol;
        if matches!(self.phase, Phase::Login | Phase::World) && !matches!(outcome, Outcome::Drop) {
            let seen = match id {
                ids::RESOURCE_PACK_STACK => Some(&mut self.startup.stack),
                ids::ITEM_REGISTRY => Some(&mut self.startup.items),
                ids::AVAILABLE_ACTOR_ID_LIST => Some(&mut self.startup.actors),
                _ => None,
            };
            if let Some(flag) = seen {
                if !std::mem::replace(flag, true) {
                    let name = bedrock_translator::packet_ids::label(id);
                    return Some(format!("native {client}: outbound {name}"));
                }
            }
        }
        match id {
            ids::NETWORK_SETTINGS if self.phase == Phase::Requested => {
                let size = match outcome {
                    Outcome::Unchanged => body.len(),
                    Outcome::Rewritten(bytes) => bytes.len(),
                    Outcome::Drop => 0,
                };
                let expected_size = if client >= 2259 { 11 } else { 10 };
                if size == expected_size {
                    self.phase = Phase::Settings;
                    None
                } else {
                    Some(format!(
                        "native {client}: unexpected NetworkSettings size {size}"
                    ))
                }
            }
            ids::PLAY_STATUS if body.len() == 4 => {
                match i32::from_be_bytes(body.try_into().ok()?) {
                    1 => Some("BDS PlayStatus=1: client outdated".into()),
                    2 => Some("BDS PlayStatus=2: server outdated".into()),
                    _ => None,
                }
            }
            ids::START_GAME
                if self.phase == Phase::Login && matches!(outcome, Outcome::Rewritten(_)) =>
            {
                self.phase = Phase::World;
                Some(format!(
                    "native {client}: StartGame translated; early inventory filtered={}",
                    self.startup.early_inventory
                ))
            }
            ids::DISCONNECT if self.phase != Phase::New => {
                let reason = bedrock_translator::diag::disconnect_reason(body)
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "unknown".into());
                let stage = if self.phase == Phase::World {
                    "client initialization"
                } else {
                    "StartGame"
                };
                Some(format!(
                    "native {client}: BDS disconnected before {stage} (reason={reason})"
                ))
            }
            _ => None,
        }
    }
}

#[cfg(all(test, not(feature = "client")))]
mod tests;
