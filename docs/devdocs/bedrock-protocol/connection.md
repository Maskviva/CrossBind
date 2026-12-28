# `bedrock-protocol/src/connection.rs`

## Overview

Per-connection translation state.

Small on purpose. The source project carries a type-keyed storage bag for
handlers to stash things in; nothing in it is ever used, because a Bedrock
packet is self-describing enough that handlers only need the packet in front
of them. Named fields instead of a `dyn Any` map means the compiler checks
every access.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
/// What the login handshake told us about one connection.
#[derive(Debug, Clone)]
pub struct ConnState {
    /// Protocol the client announced, or 0 before the handshake.
    pub client_protocol: u32,
    /// Protocol this server speaks. Fixed for the process lifetime.
    pub server_protocol: u32,
    /// Set once we have decided this connection cannot be translated, so the
    /// warning is logged once instead of once per packet.
    pub warned_unsupported: bool,
    /// Direction and packet id of every translation failure already reported,
    /// so each one is logged once instead of once per packet. Same reasoning
    /// as `warned_unsupported`, and it matters more here: the packets that
    /// fail are usually chunk packets, which arrive in the hundreds per
    /// second, and a first line buried under a thousand identical ones is a
    /// line nobody reads. Drained with the connection, so a reconnect starts
    /// loud again. See `first_failure`.
    reported_failures: HashSet<(Direction, u16)>,
    /// Messages a handler wants surfaced, drained by the pipeline after each
    /// packet.
    ///
    /// Handlers cannot log directly: this crate deliberately has no logging
    /// dependency so it stays testable without a running server. Passing the
    /// buffer through state costs nothing (an empty `Vec` does not allocate)
    /// and keeps the handler signature to two arguments.
    pub notices: Vec<String>,
    /// Item identifier -> network id, learned from the server's `ItemRegistry`.
    ///
    /// 1.26.40 made item descriptors nominal where every earlier version was
    /// numeric, so translating a stack request down needs a name-to-id table.
    /// The server hands one over during the spawn sequence; this is a cache of
    /// it, not anything invented here. Empty until that packet arrives, and a
    /// miss makes the handler refuse rather than guess.
    pub item_ids: HashMap<String, i32>,
    /// The same table inverted, for the upgrade direction.
    pub item_names: HashMap<i32, String>,
}
```

```rust
    /// Has the client announced its protocol yet?
    pub fn is_identified(&self) -> bool {
        self.client_protocol != 0
    }
```

```rust
    /// Same version on both ends: nothing to translate.
    pub fn is_native(&self) -> bool {
        self.client_protocol == self.server_protocol
    }
```

```rust
    /// Can this connection be translated at all?
    ///
    /// A native client is always fine even if its version predates the
    /// translatable range — there is simply nothing to do for it.
    pub fn is_supported(&self) -> bool {
        self.is_native()
            || (versions::is_translatable(self.client_protocol)
                && versions::is_translatable(self.server_protocol))
    }
```
