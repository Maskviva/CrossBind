# `crossbind-mod/src/lib.rs`

## Overview

Crossbind — cross-version protocol adaptation for LeviLamina.

Lets Bedrock clients on a different protocol version than the server join
and play, by rewriting packets in flight.

### How it hangs together

```text
  BDS network stack
    └─ loader packet hook        raw bytes, one packet, header already split off
         └─ this mod             looks up the connection, calls translate()
              └─ bedrock-protocol  runs the chain of version steps
```

This crate is deliberately thin. Everything version-specific lives in
`bedrock-protocol`, which has no dependency on the loader and is testable
without a running server; what remains here is state keyed by connection id,
plus the glue to the hook.

### Threading

Packet callbacks are not promised the game thread — see the loader's
`packet` module. All state therefore lives behind a `Mutex`, and nothing
here touches the world.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
/// Built once at enable, read from every packet callback.
static REGISTRY: OnceLock<Registry> = OnceLock::new();
```

```rust
/// Per-connection translation state, keyed by the loader's connection id.
///
/// The id is available before a `Player` exists, which is exactly when the
/// login handshake — the whole reason this mod works — is happening.
static CONNECTIONS: OnceLock<Mutex<HashMap<u64, ConnState>>> = OnceLock::new();
```

```rust
        // Read the protocol from the running server rather than hardcoding it.
        // `SharedConstants::NetworkProtocolVersion()`, surfaced through the
        // existing `server_info_str` ABI slot — no new plumbing needed.
        let server_protocol = ctx.server().protocol_version()? as u32;
        logger.info(&format!(
            "server speaks {}",
            versions::describe(server_protocol)
        ));
```

```rust
        // Refuse to install rather than half-work.
        //
        // The base step rewrites the protocol number in `Login`, which is what
        // stops BDS rejecting a mismatched client. If there is no chain to
        // actually translate that client's packets, installing anyway would
        // spoof the handshake and then feed the player untranslated packets —
        // turning a clean "wrong version" screen into a client that connects
        // and then breaks in confusing ways. Doing nothing is the better
        // failure here.
        if !versions::is_translatable(server_protocol) {
            logger.warn(&format!(
                "{} is not a version crossbind can translate; staying inactive so \
                 clients still get a normal version-mismatch screen",
                versions::describe(server_protocol)
            ));
            logger.warn(&format!(
                "translatable server versions: {}",
                versions::TRANSLATABLE
                    .iter()
                    .map(|p| versions::describe(*p))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
            return Ok(());
        }
```

```rust
        // Both directions through one interceptor: the chain lookup and the
        // state lock are the same either way, and splitting them would double
        // the lock traffic for no benefit.
        ctx.packets()
            .intercept(HookDirection::Both, move |packet| {
                let direction = match packet.direction() {
                    HookDirection::Outbound => Direction::Clientbound,
                    _ => Direction::Serverbound,
                };
```

```rust
                let mut guard = match connections().lock() {
                    Ok(guard) => guard,
                    // A poisoned lock means a previous callback panicked. Keep
                    // forwarding packets rather than taking the server down
                    // with us; the panic was already logged.
                    Err(poisoned) => poisoned.into_inner(),
                };
                let state = guard
                    .entry(packet.conn_id())
                    .or_insert_with(|| ConnState::new(server_protocol));
```

```rust
                // Collect notices while still holding the lock, but log after
                // releasing it: logging is not on our critical path and the
                // lock guards the hottest structure in the mod.
                let notices = result.notices;
                drop(guard);
```

```rust
        // Without this the connection map grows for the life of the process:
        // a client that fails the handshake never becomes a player, so no
        // player event ever fires for it.
        ctx.packets()
            .on_connection(|conn_id, _address, state| {
                if state == ConnectionState::Closed {
                    if let Ok(mut guard) = connections().lock() {
                        guard.remove(&conn_id);
                    }
                }
            })?
            .forget();
```

```rust
    fn on_disable(&mut self, ctx: &ModContext) -> Result<()> {
        // The interceptors were `forget()`-ten, so the loader drops them when
        // the mod goes away. Just release the state.
        if let Ok(mut guard) = connections().lock() {
            guard.clear();
        }
        ctx.logger().info("crossbind disabled");
        Ok(())
    }
}
```
