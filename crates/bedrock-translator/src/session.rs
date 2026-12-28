use crate::{build_registry, translate, versions, ConnState, Direction, Registry, Translation};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionError {
    Unknown(String),
    NoPath { client: u32, server: u32 },
}

impl fmt::Display for VersionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown(v) => write!(f, "unknown Bedrock version: {v}"),
            Self::NoPath { client, server } => {
                write!(f, "no adjacent path from {client} to {server}")
            }
        }
    }
}
impl std::error::Error for VersionError {}

pub struct Session {
    registry: Registry,
    state: ConnState,
}

impl Session {
    pub fn new(client: impl ToString, server: impl ToString) -> Result<Self, VersionError> {
        fn parse(input: String) -> Result<u32, VersionError> {
            versions::resolve(&input).ok_or(VersionError::Unknown(input))
        }
        let client = parse(client.to_string())?;
        let server = parse(server.to_string())?;
        let registry = build_registry(server);
        if registry.chain(client).is_none() {
            return Err(VersionError::NoPath { client, server });
        }
        let mut state = ConnState::new(server);
        state.identify(client);
        Ok(Self { registry, state })
    }

    pub fn route(&self, way: Direction) -> Vec<u32> {
        let mut path = vec![self.state.client_protocol];
        path.extend(
            self.registry
                .chain(self.state.client_protocol)
                .unwrap()
                .serverbound
                .iter()
                .map(|s| s.server_protocol),
        );
        if way == Direction::Clientbound {
            path.reverse();
        }
        path
    }

    pub fn convert(&mut self, way: Direction, id: u16, body: &[u8]) -> Translation {
        if self.state.is_native() {
            return Translation {
                filtered: false,
                outcome: crate::Outcome::Unchanged,
                notices: vec![],
            };
        }
        if way == Direction::Serverbound
            && matches!(
                id,
                crate::packet_ids::ids::LOGIN | crate::packet_ids::ids::REQUEST_NETWORK_SETTINGS
            )
            && !body.starts_with(&self.state.client_protocol.to_be_bytes())
        {
            return Translation {
                filtered: false,
                outcome: crate::Outcome::Drop,
                notices: vec!["handshake does not match the chosen client version".into()],
            };
        }
        translate(&self.registry, &mut self.state, way, id, body)
    }
}
