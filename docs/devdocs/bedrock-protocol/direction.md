# `bedrock-protocol/src/direction.rs`

## Overview

Packet travel direction.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
/// Which way a packet is going, from the server's point of view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Client to server. Translated **up**: client version -> server version.
    Serverbound,
    /// Server to client. Translated **down**: server version -> client version.
    Clientbound,
}
```
