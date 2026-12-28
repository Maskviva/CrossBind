# `bedrock-protocol/src/rewriter/actor_event.rs`

## Overview

`ActorEvent` ids.

One packet, one field — but the field is an id that shifts, and the packet
is common enough (every hurt animation, every eat, every death) that getting
it wrong is immediately visible in game.

### Why downgrading drops instead of substituting

Sound events have an `Undefined` sentinel, so an unknown sound can be
remapped onto it harmlessly. `ActorEvent` has no such value: every id means
a specific animation. Collapsing an unknown event onto some neighbouring id
would make an entity play the wrong animation, which looks like a bug in the
game rather than a missing feature. Dropping the packet just means the
animation does not play.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
#[derive(Clone, Copy)]
pub struct ActorEventRewriter {
    shift: IdShift,
    /// True when the client speaks the newer of the two versions.
    client_is_newer: bool,
}
```

```rust
    /// `ActorEvent`: runtime id, event id, then a varint data payload.
    fn actor_event(&self, w: &mut PacketWrapper, direction: Direction) -> Result<()> {
        w.passthrough::<UVarInt64>()?; // target runtime id
        let event_id = w.read::<Byte>()? as u32;
```

```rust
        let inserted_range = self.shift.insert_at..self.shift.insert_at + self.shift.count;
        if inserted_range.contains(&event_id) {
            // The destination version has no id for this event at all.
            w.cancel();
            return Ok(());
        }
        w.write::<Byte>(self.shift.down(event_id) as u8);
        Ok(()) // the varint data payload is copied by `finish`
    }
```
