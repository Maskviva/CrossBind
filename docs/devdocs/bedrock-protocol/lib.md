# `bedrock-protocol/src/lib.rs`

## Overview

Cross-version Bedrock protocol translation.

Lets a client on one protocol version play on a server running another, by
rewriting packets in flight.

```no_run
use bedrock_protocol::{ConnState, Direction, Outcome, Translator};

### fn demo(body: &[u8]) {
// Once, at startup: build the chains for this server's protocol.
let registry = bedrock_protocol::build_registry(944);

// Per connection.
let mut state = ConnState::new(944);

// Per packet.
let result = bedrock_protocol::translate(
    &registry, &mut state, Direction::Clientbound, 39, body,
);
match result.outcome {
    Outcome::Unchanged => { /* forward the original bytes */ }
    Outcome::Rewritten(bytes) => { /* forward `bytes` */ }
    Outcome::Drop => { /* swallow it */ }
}
### }
```

### Shape of the thing

```text
  Registry          built once; BFS from the server's protocol outward
    └─ Chain        per client protocol: the ordered steps, both directions
         └─ Translator   one hop between adjacent versions
              └─ Handler     one packet: read fields, write fields
```

A packet with no handler anywhere in its chain is forwarded byte for byte.
That is what makes this tractable: a version bump changes a handful of the
~250 packets, and only those need code.

### What it does not do

Translation is best-effort and version pairs differ in how complete they
are. Where a packet cannot be faithfully converted the step drops it, which
costs a feature rather than the connection. Gaps are documented on the step
that owns them — see [`steps`].

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
/// Build the translation registry for a server speaking `server_protocol`.
///
/// Does all the graph work up front, so the packet path never searches, never
/// caches and never locks.
pub fn build_registry(server_protocol: u32) -> Registry {
    Registry::build(
        server_protocol,
        vec![Arc::new(base::create(server_protocol))],
        steps::all(),
    )
}
```

```rust
/// One-line summary of what a registry can serve, for a startup log.
pub fn describe_support(registry: &Registry) -> String {
    let clients: Vec<String> = registry
        .supported_clients()
        .into_iter()
        .filter(|protocol| *protocol != registry.server_protocol())
        .map(versions::describe)
        .collect();
    if clients.is_empty() {
        return format!(
            "server is {}; no other versions can be translated",
            versions::describe(registry.server_protocol())
        );
    }
    format!(
        "server is {}; also accepting {}",
        versions::describe(registry.server_protocol()),
        clients.join(", ")
    )
}
```

```rust
    #[test]
    fn base_step_runs_even_for_a_native_client() {
        // The login rewrite has to happen regardless of version, and a native
        // client still needs its protocol read so logs name it correctly.
        let registry = build_registry(944);
        assert_eq!(registry.base().len(), 1);
        assert!(registry.chain(944).unwrap().is_empty());
    }
```

```rust
        // RequestNetworkSettings carrying protocol 975, big-endian.
        let body = 975i32.to_be_bytes();
        let result = translate(
            &registry,
            &mut state,
            Direction::Serverbound,
            packet_ids::ids::REQUEST_NETWORK_SETTINGS,
            &body,
        );
```

```rust
    #[test]
    fn an_unreachable_client_warns_once_then_stays_quiet() {
        let registry = build_registry(944);
        let mut state = ConnState::new(944);
        state.client_protocol = 729; // recognised, not translatable
```

```rust
        // The packet trace also rides the notices channel, so count only the
        // warnings. Asserting on the total made this test a hostage of whether
        // tracing happened to be on.
        let first = translate(&registry, &mut state, Direction::Clientbound, 200, &[0u8]);
        assert_eq!(warnings(&first), 1);
```

```rust
        // SetActorData with a truncated metadata list: the handler must fail
        // and the pipeline must fall back to the untouched input rather than
        // emit whatever it managed to write first.
        let body = [0x01u8, 0xFF];
        let result = translate(
            &registry,
            &mut state,
            Direction::Clientbound,
            packet_ids::ids::SET_ACTOR_DATA,
            &body,
        );
        assert_eq!(result.outcome, Outcome::Unchanged);
        assert_eq!(warnings(&result), 1);
    }
```

```rust
    /// Notices that are not packet-trace lines.
    fn warnings(result: &crate::pipeline::Translation) -> usize {
        result
            .notices
            .iter()
            .filter(|n| !n.starts_with("trace "))
            .count()
    }
}
```
