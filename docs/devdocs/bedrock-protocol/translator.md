# `bedrock-protocol/src/translator.rs`

## Overview

One translation step: a single hop between two adjacent protocol versions.

A step is a table of per-packet handlers. Packets with no handler pass
through byte-for-byte, which is what makes this tractable: of ~250 packets,
a version bump typically changes a handful, and only those need code.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
/// Transforms one packet body in place.
///
/// `Send + Sync` because packet callbacks are not promised the game thread —
/// see the threading note in the loader's `packet` module. Handlers are pure
/// functions over the wrapper plus connection state, so this costs nothing.
pub type Handler = Box<dyn Fn(&mut PacketWrapper, &mut ConnState) -> Result<()> + Send + Sync>;
```

```rust
/// A translation step between two adjacent versions.
///
/// The naming follows the source project: `server_protocol` is the version this
/// step outputs on the serverbound side, `client_protocol` the version it
/// accepts. A step with `server=860, client=898` upgrades a v898 client's
/// packets into v860 form, and downgrades v860 server packets into v898 form.
pub struct Translator {
    pub name: &'static str,
    pub server_protocol: u32,
    pub client_protocol: u32,
    clientbound: HashMap<u16, Handler>,
    serverbound: HashMap<u16, Handler>,
    cancel_clientbound: HashSet<u16>,
    cancel_serverbound: HashSet<u16>,
}
```

```rust
    /// Register a handler. Panics on a duplicate registration, because a
    /// silently overwritten handler is a bug that would otherwise only show up
    /// as a corrupted packet on a specific version pair.
    pub fn register(
        mut self,
        direction: Direction,
        packet_id: u16,
        handler: impl Fn(&mut PacketWrapper, &mut ConnState) -> Result<()> + Send + Sync + 'static,
    ) -> Translator {
        // Copied out before the field borrow below: `table` borrows one of
        // `self`'s fields, and reading `self.name` inside the same expression
        // relies on the borrow checker splitting fields through a `match`.
        // It does, but the rule is subtle enough that spelling it out is
        // cheaper than the next person having to re-derive it.
        let name = self.name;
        let table = match direction {
            Direction::Clientbound => &mut self.clientbound,
            Direction::Serverbound => &mut self.serverbound,
        };
        assert!(
            table.insert(packet_id, Box::new(handler)).is_none(),
            "{}: duplicate {} handler for packet {}",
            name,
            direction.as_str(),
            packet_id
        );
        self
    }
```

```rust
    /// Shorthand for the common case: a clientbound-only change.
    pub fn clientbound(
        self,
        packet_id: u16,
        handler: impl Fn(&mut PacketWrapper, &mut ConnState) -> Result<()> + Send + Sync + 'static,
    ) -> Translator {
        self.register(Direction::Clientbound, packet_id, handler)
    }
```

```rust
    /// Shorthand for a serverbound-only change.
    pub fn serverbound(
        self,
        packet_id: u16,
        handler: impl Fn(&mut PacketWrapper, &mut ConnState) -> Result<()> + Send + Sync + 'static,
    ) -> Translator {
        self.register(Direction::Serverbound, packet_id, handler)
    }
```

```rust
    /// Drop this packet entirely in the given direction.
    ///
    /// The honest answer for a packet the other side has no concept of. Dropping
    /// costs a feature; forwarding an unknown packet costs the connection.
    pub fn cancel(mut self, direction: Direction, packet_id: u16) -> Translator {
        match direction {
            Direction::Clientbound => self.cancel_clientbound.insert(packet_id),
            Direction::Serverbound => self.cancel_serverbound.insert(packet_id),
        };
        self
    }
```

```rust
    /// Cancel several at once.
    pub fn cancel_all(mut self, direction: Direction, packet_ids: &[u16]) -> Translator {
        for id in packet_ids {
            self = self.cancel(direction, *id);
        }
        self
    }
```

```rust
    /// Does this step do anything at all for this packet?
    pub fn touches(&self, direction: Direction, packet_id: u16) -> bool {
        self.is_cancelled(direction, packet_id) || self.handler(direction, packet_id).is_some()
    }
```
