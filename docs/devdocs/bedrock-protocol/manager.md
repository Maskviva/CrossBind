# `bedrock-protocol/src/manager.rs`

## Overview

Builds the translation chains, once, at startup.

### Why the paths are precomputed

A server speaks exactly one protocol for its whole life. That collapses the
general "path between any two versions" problem into "path from each client
version to *this* server version" — a fixed, small set that can be solved
once during startup with a BFS per client version.

The payoff is that the packet path does no graph search, no cache lookup and
takes no lock: it indexes a `HashMap` by client protocol and gets a ready
`Vec` of steps. On a hot loop that runs for every packet of every player,
that is the difference that matters.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
/// The ordered steps for one client protocol, in both directions.
#[derive(Clone, Default)]
pub struct Chain {
    /// Applied to client -> server packets, in order.
    pub serverbound: Vec<Arc<Translator>>,
    /// Applied to server -> client packets, in order.
    ///
    /// The reverse of `serverbound`: a packet leaving a v860 server for a v975
    /// client goes 860 -> 898 -> 924 -> 944 -> 975, which is the upgrade path
    /// walked backwards.
    pub clientbound: Vec<Arc<Translator>>,
}
```

```rust
    /// Step names in serverbound order, for logging.
    pub fn describe(&self) -> String {
        if self.serverbound.is_empty() {
            return "direct (no translation)".to_owned();
        }
        self.serverbound
            .iter()
            .map(|step| step.name)
            .collect::<Vec<_>>()
            .join(" -> ")
    }
}
```

```rust
/// Every registered step, plus the chains derived from them.
pub struct Registry {
    server_protocol: u32,
    /// Steps that run for every connection regardless of version — the login
    /// interception that discovers the client's protocol in the first place.
    base: Vec<Arc<Translator>>,
    /// client protocol -> chain. Missing means unreachable.
    chains: HashMap<u32, Chain>,
}
```

```rust
impl Registry {
    /// Solve every reachable client protocol for one server protocol.
    ///
    /// `steps` are the version-to-version translators; `base` runs for every
    /// connection ahead of them.
    pub fn build(
        server_protocol: u32,
        base: Vec<Arc<Translator>>,
        steps: Vec<Arc<Translator>>,
    ) -> Registry {
        // Edge direction matches the serverbound flow: a step that accepts
        // `client_protocol` and emits `server_protocol` is an edge
        // client -> server. Walking outward from the server protocol along
        // reversed edges therefore enumerates every client that can reach it.
        let mut incoming: HashMap<u32, Vec<Arc<Translator>>> = HashMap::new();
        for step in &steps {
            incoming
                .entry(step.server_protocol)
                .or_default()
                .push(Arc::clone(step));
        }
```

```rust
        let mut chains: HashMap<u32, Chain> = HashMap::new();
        // The server's own protocol needs no steps, but must be present so a
        // native client resolves to a chain rather than to "unreachable".
        chains.insert(server_protocol, Chain::default());
```

```rust
        // BFS outward from the server. Because it is breadth-first, the first
        // chain found for a version is the shortest one — fewest hops means
        // fewest chances to mangle a packet.
        while let Some(current) = queue.pop_front() {
            let Some(candidates) = incoming.get(&current) else {
                continue;
            };
            for step in candidates {
                let next = step.client_protocol;
                if !seen.insert(next) {
                    continue;
                }
                let parent = chains.get(&current).cloned().unwrap_or_default();
                let mut serverbound = Vec::with_capacity(parent.serverbound.len() + 1);
                // The new step runs first: it converts the client's packet into
                // the next version along, and the parent chain carries it the
                // rest of the way to the server.
                serverbound.push(Arc::clone(step));
                serverbound.extend(parent.serverbound.iter().cloned());
```

```rust
    /// The chain for a client protocol, or `None` if it cannot reach us.
    pub fn chain(&self, client_protocol: u32) -> Option<&Chain> {
        self.chains.get(&client_protocol)
    }
```

```rust
    /// Client protocols this registry can serve, ascending.
    pub fn supported_clients(&self) -> Vec<u32> {
        let mut out: Vec<u32> = self.chains.keys().copied().collect();
        out.sort_unstable();
        out
    }
}
```

```rust
    /// The same shape as the real registry: a chain of adjacent versions with
    /// steps in both directions between each neighbouring pair.
    fn ladder(server_protocol: u32) -> Registry {
        let versions = [859u32, 860, 898, 924, 944, 975];
        let mut steps = Vec::new();
        for pair in versions.windows(2) {
            let (lo, hi) = (pair[0], pair[1]);
            steps.push(step("down", lo, hi)); // hi client -> lo server
            steps.push(step("up", hi, lo)); // lo client -> hi server
        }
        Registry::build(server_protocol, Vec::new(), steps)
    }
```

```rust
    #[test]
    fn chain_length_is_the_number_of_hops() {
        let reg = ladder(860);
        // 975 -> 944 -> 924 -> 898 -> 860 is four hops.
        assert_eq!(reg.chain(975).unwrap().len(), 4);
        assert_eq!(reg.chain(898).unwrap().len(), 1);
        assert_eq!(reg.chain(859).unwrap().len(), 1);
    }
```

```rust
    #[test]
    fn serverbound_chain_walks_toward_the_server() {
        let reg = ladder(860);
        let chain = reg.chain(975).unwrap();
        // Each step must consume what the previous one produced.
        assert_eq!(chain.serverbound[0].client_protocol, 975);
        for pair in chain.serverbound.windows(2) {
            assert_eq!(
                pair[0].server_protocol, pair[1].client_protocol,
                "chain is not contiguous"
            );
        }
        assert_eq!(chain.serverbound.last().unwrap().server_protocol, 860);
    }
```

```rust
    #[test]
    fn breadth_first_picks_the_shortest_route() {
        // A direct 975 -> 860 shortcut should beat the four-hop ladder.
        let mut steps = vec![step("shortcut", 860, 975)];
        for pair in [859u32, 860, 898, 924, 944, 975].windows(2) {
            steps.push(step("down", pair[0], pair[1]));
            steps.push(step("up", pair[1], pair[0]));
        }
        let reg = Registry::build(860, Vec::new(), steps);
        assert_eq!(reg.chain(975).unwrap().len(), 1);
    }
}
```
