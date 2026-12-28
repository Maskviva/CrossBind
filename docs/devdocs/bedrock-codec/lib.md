# `bedrock-codec/src/lib.rs`

## Overview

Bedrock protocol wire format: a reader, a writer, and a field type system.

The unit of work is a [`PacketWrapper`]: it holds an input buffer and an
output buffer, and a handler walks the packet field by field, choosing per
field whether to copy it, drop it, insert one, or re-encode it. That is the
whole trick behind version translation — you never deserialize a packet into
a struct, you stream it through and touch only what changed.

```
use bedrock_codec::prelude::*;

// v860 -> v898 MobEffect gained a trailing "ambient" flag.
### fn demo(w: &mut PacketWrapper) -> Result<()> {
w.passthrough::<UVarInt64>()?;  // target runtime id
w.passthrough::<Byte>()?;       // event id
w.passthrough::<VarInt>()?;     // effect id
w.write::<Bool>(false);         // ambient (new in v898)
### Ok(())
### }
```

### Field types

A field type is a zero-sized marker implementing [`Codec`], with the decoded
Rust type as [`Codec::Value`]. Dispatch is static, so `passthrough::<VarInt>()`
compiles to the same code as a hand-written read-then-write pair — no trait
objects, no allocation, nothing to inline through.

Composites nest: [`Array<C>`], [`Optional<C>`]. Version-specific shapes are
separate types rather than a runtime flag, so a handler naming
`ItemInstanceV975` cannot accidentally decode a v944 stack.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
/// What went wrong while decoding. Every variant means "this packet is not the
/// shape we expected", which callers must treat as "forward the original bytes
/// untouched" — never as "send a half-rewritten packet".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Ran off the end of the input.
    Eof {
        /// Bytes the read wanted.
        needed: usize,
        /// Bytes actually left.
        remaining: usize,
    },
    /// A varint kept going past the width of its target type.
    VarIntTooLong,
    /// A length prefix exceeded the protocol's own limit.
    LengthLimit {
        got: usize,
        limit: usize,
    },
    /// A string field was not valid UTF-8.
    BadUtf8,
    /// A discriminant selected a case that does not exist (unknown NBT tag,
    /// game rule type, ActorData value type, …).
    BadDiscriminant {
        what: &'static str,
        value: i64,
    },
    /// Structurally fine, but semantically impossible — nesting too deep, an
    /// enum label with no numeric counterpart, and so on.
    Invalid(&'static str),
}
```

```rust
/// A serializable packet field.
///
/// Implementors are zero-sized markers; the interesting part is
/// [`Codec::Value`], the Rust type the field decodes to.
pub trait Codec {
    /// Decoded representation of this field.
    type Value;
```

```rust
pub mod prelude {
    //! Everything a translation handler needs.
    pub use crate::types::*;
    pub use crate::{Codec, Error, PacketWrapper, Reader, Result, Writer};
}
```
