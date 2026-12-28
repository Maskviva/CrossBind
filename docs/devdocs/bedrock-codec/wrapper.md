# `bedrock-codec/src/wrapper.rs`

## Overview

[`PacketWrapper`] — read/transform/write over a single packet body.

Two buffers, not one. A handler reads fields from the input and decides, per
field, what reaches the output:

| operation                  | reads | writes | meaning                       |
|----------------------------|-------|--------|-------------------------------|
| [`PacketWrapper::passthrough`] | yes | yes | field unchanged between versions |
| [`PacketWrapper::read`]        | yes | no  | field removed from the output    |
| [`PacketWrapper::write`]       | no  | yes | field inserted into the output   |
| [`PacketWrapper::map`]         | yes | yes | same value, different encoding   |

Whatever the handler never reads is appended verbatim by
[`PacketWrapper::finish`]. That is deliberate: a handler that only cares
about the first three fields of a 40-field packet writes three lines, and
stays correct when a later field changes in a version it does not translate.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
impl<'a> PacketWrapper<'a> {
    pub fn new(payload: &'a [u8]) -> PacketWrapper<'a> {
        PacketWrapper {
            // Rewrites are usually within a few bytes of the original, so start
            // at the input size and let a growing packet reallocate once.
            writer: Writer::with_capacity(payload.len()),
            reader: Reader::new(payload),
            cancelled: false,
        }
    }
```

```rust
    /// Escape hatch for shapes the type system would only obscure — a length
    /// prefix computed from a re-encoded sub-block, say. Prefer the typed
    /// operations; reach for this when a handler would otherwise fight them.
    pub fn reader(&mut self) -> &mut Reader<'a> {
        &mut self.reader
    }
```

```rust
    /// Escape hatch, as [`PacketWrapper::reader`].
    pub fn writer(&mut self) -> &mut Writer {
        &mut self.writer
    }
```

```rust
    /// Drop this packet. The pipeline stops translating and tells the loader to
    /// swallow it — the right move for a packet the target version has no
    /// concept of.
    pub fn cancel(&mut self) {
        self.cancelled = true;
    }
```

```rust
    /// Copy one field through unchanged, returning its value.
    pub fn passthrough<C: Codec>(&mut self) -> Result<C::Value> {
        let value = C::read(&mut self.reader)?;
        C::write(&mut self.writer, &value);
        Ok(value)
    }
```

```rust
    /// Consume a field without emitting it: the field is gone from the output.
    pub fn read<C: Codec>(&mut self) -> Result<C::Value> {
        C::read(&mut self.reader)
    }
```

```rust
    /// Emit a field that was not in the input.
    pub fn write<C: Codec>(&mut self, value: C::Value) {
        C::write(&mut self.writer, &value);
    }
```

```rust
    /// Re-encode a field: read it as `From`, write it as `To`.
    ///
    /// The bound is what makes this safe — both codecs must decode to the same
    /// Rust type, so `map::<IntLe, UVarInt>()` compiles while
    /// `map::<IntLe, Str>()` does not.
    pub fn map<From, To>(&mut self) -> Result<From::Value>
    where
        From: Codec,
        To: Codec<Value = From::Value>,
    {
        let value = From::read(&mut self.reader)?;
        To::write(&mut self.writer, &value);
        Ok(value)
    }
```

```rust
    /// Copy every remaining byte through. Use when the tail is version-stable
    /// and you want to be explicit about it; [`PacketWrapper::finish`] does the
    /// same thing implicitly.
    pub fn passthrough_all(&mut self) {
        let rest = self.reader.read_remaining();
        self.writer.write_bytes(rest);
    }
```

```rust
    /// A count-prefixed run where the elements need per-item logic.
    ///
    /// Copies the count through, then calls `each` that many times. Saves the
    /// `let n = w.passthrough::<UVarInt>()?; for _ in 0..n {}` boilerplate that
    /// otherwise appears in most handlers — and centralises the `usize` cast so
    /// an absurd count can't turn into a huge loop.
    pub fn passthrough_each(
        &mut self,
        mut each: impl FnMut(&mut Self) -> Result<()>,
    ) -> Result<usize> {
        let count = self.reader.read_count()?;
        self.writer.write_count(count);
        for _ in 0..count {
            each(self)?;
        }
        Ok(count)
    }
```

```rust
    /// Finish: emitted output plus any input the handler never looked at.
    pub fn finish(mut self) -> Vec<u8> {
        let rest = self.reader.read_remaining();
        self.writer.write_bytes(rest);
        self.writer.into_vec()
    }
}
```
