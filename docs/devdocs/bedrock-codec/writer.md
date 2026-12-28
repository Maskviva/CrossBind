# `bedrock-codec/src/writer.rs`

## Overview

Append-only output buffer. Mirrors [`crate::Reader`] method for method.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
    /// Pre-size for a rewrite whose output is usually close to its input.
    pub fn with_capacity(cap: usize) -> Writer {
        Writer {
            buf: Vec::with_capacity(cap),
        }
    }
```

```rust
    /// uvarint count, for hand-rolled loops that write elements themselves.
    pub fn write_count(&mut self, count: usize) {
        self.write_uvarint(count as u32);
    }
}
```
