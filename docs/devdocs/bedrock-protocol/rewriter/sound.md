# `bedrock-protocol/src/rewriter/sound.rs`

## Overview

`LevelSoundEvent` ids and the entity metadata that embeds them.

Five packets carry an actor-data list, and one of its keys holds a sound
event id. Getting to that list means walking every field in front of it,
which is why these handlers look like long sequences of `passthrough` — each
line is a field that must be stepped over exactly right to reach the next.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
/// Remaps sound ids in both directions for one version boundary.
#[derive(Clone, Copy)]
pub struct SoundRewriter {
    shift: IdShift,
    /// True when the client speaks the **newer** of the two versions.
    ///
    /// This is what decides which way each direction remaps, and it cannot be
    /// inferred from the direction alone: a downgrade step and an upgrade step
    /// both have a clientbound side, and they need opposite arithmetic.
    client_is_newer: bool,
    /// The metadata key whose value is a sound event id.
    sound_key: u32,
    /// Metadata keys the older version has no slot for.
    dropped_keys: &'static [u32],
    /// When set, `register` leaves `LevelSoundEvent` alone so the step can own
    /// it. Needed where the packet changed by more than the id numbering — at
    /// v944 <-> v975 it also gained a trailing optional, and the id remap alone
    /// would leave that field missing.
    skip_level_sound_event: bool,
    /// Whether item stacks are encoded differently on the two sides.
    ///
    /// Two of the packets below carry an item stack, and reaching the metadata
    /// list means stepping over it. At the v944 <-> v975 boundary the stack
    /// encoding itself changed, so stepping over it with the wrong codec
    /// desynchronises everything after it — including the metadata this
    /// rewriter exists to fix.
    item_encoding_changed: bool,
}
```

```rust
    /// Leave `LevelSoundEvent` unregistered so the calling step can handle it.
    pub fn without_level_sound_event(mut self) -> SoundRewriter {
        self.skip_level_sound_event = true;
        self
    }
```

```rust
    /// Declare that item stacks are encoded differently on the two sides.
    pub fn with_item_encoding_change(mut self) -> SoundRewriter {
        self.item_encoding_changed = true;
        self
    }
```

```rust
    /// Is this direction heading toward the newer of the two versions?
    fn going_to_newer(&self, direction: Direction) -> bool {
        match direction {
            Direction::Clientbound => self.client_is_newer,
            Direction::Serverbound => !self.client_is_newer,
        }
    }
```

```rust
    /// Remap for a packet travelling in `direction`.
    fn remap(&self, direction: Direction, id: u32) -> u32 {
        if self.going_to_newer(direction) {
            self.shift.up(id)
        } else {
            self.shift.down(id)
        }
    }
```

```rust
    /// Step over an item stack, converting it if the boundary changed its shape.
    fn item(&self, w: &mut PacketWrapper, direction: Direction) -> Result<()> {
        if !self.item_encoding_changed {
            w.passthrough::<ItemInstance>()?;
            return Ok(());
        }
        if self.going_to_newer(direction) {
            w.map::<ItemInstance, ItemInstanceV975>()?;
        } else {
            w.map::<ItemInstanceV975, ItemInstance>()?;
        }
        Ok(())
    }
```

```rust
    /// Should metadata keys be filtered for a packet travelling this way?
    ///
    /// Only when the destination is the older version — the newer side has the
    /// slots, so nothing needs removing in the other direction.
    fn should_drop_keys(&self, direction: Direction) -> bool {
        if self.dropped_keys.is_empty() {
            return false;
        }
        // Filtering is only needed when the destination is the older side.
        !self.going_to_newer(direction)
    }
```

```rust
    /// Read the metadata list, filter and remap it, write it back.
    fn rewrite_actor_data(&self, w: &mut PacketWrapper, direction: Direction) -> Result<()> {
        let mut entries = w.read::<ActorDataList>()?;
        if self.should_drop_keys(direction) {
            entries.retain(|entry| !self.dropped_keys.contains(&entry.key));
        }
        for entry in &mut entries {
            if entry.key != self.sound_key {
                continue;
            }
            // Only the integer cases hold a sound id. A rule that also fired on
            // Byte or Float would silently corrupt an unrelated field that
            // happens to reuse this key number on some other entity type.
            if let Some(current) = entry.value.as_int() {
                let remapped = self.remap(direction, current as u32);
                entry.value.set_int(remapped as i64);
            }
        }
        w.write::<ActorDataList>(entries);
        Ok(())
    }
```

```rust
    /// `LevelSoundEvent` — the id is the first field.
    fn level_sound_event(&self, w: &mut PacketWrapper, direction: Direction) -> Result<()> {
        let event_id = w.read::<UVarInt>()?;
        w.write::<UVarInt>(self.remap(direction, event_id));
        Ok(())
    }
```

```rust
    /// `SetActorData`: runtime id, then the metadata list.
    fn set_actor_data(&self, w: &mut PacketWrapper, direction: Direction) -> Result<()> {
        w.passthrough::<UVarInt64>()?; // target runtime id
        self.rewrite_actor_data(w, direction)
        // Synched properties and tick follow, and are copied by `finish`.
    }
```

```rust
    /// `AddActor`: eight scalars and an attribute list before the metadata.
    fn add_actor(&self, w: &mut PacketWrapper, direction: Direction) -> Result<()> {
        w.passthrough::<VarInt64>()?; // target actor id
        w.passthrough::<UVarInt64>()?; // target runtime id
        w.passthrough::<Str>()?; // actor type
        w.passthrough::<Vec3>()?; // position
        w.passthrough::<Vec3>()?; // velocity
        w.passthrough::<Vec2>()?; // rotation
        w.passthrough::<FloatLe>()?; // y head rotation
        w.passthrough::<FloatLe>()?; // y body rotation
        w.passthrough_each(|w| {
            w.passthrough::<Str>()?; // attribute name
            w.passthrough::<FloatLe>()?; // min
            w.passthrough::<FloatLe>()?; // current
            w.passthrough::<FloatLe>()?; // max
            Ok(())
        })?;
        self.rewrite_actor_data(w, direction)
    }
```

```rust
    /// `AddItemActor`: ids, the item stack, then position and velocity.
    fn add_item_actor(&self, w: &mut PacketWrapper, direction: Direction) -> Result<()> {
        w.passthrough::<VarInt64>()?; // target actor id
        w.passthrough::<UVarInt64>()?; // target runtime id
        self.item(w, direction)?; // item
        w.passthrough::<Vec3>()?; // position
        w.passthrough::<Vec3>()?; // velocity
        self.rewrite_actor_data(w, direction)
    }
```

```rust
    /// `AddPlayer`: identity, transform, carried item, game type.
    fn add_player(&self, w: &mut PacketWrapper, direction: Direction) -> Result<()> {
        w.passthrough::<Uuid>()?;
        w.passthrough::<Str>()?; // player name
        w.passthrough::<UVarInt64>()?; // target runtime id
        w.passthrough::<Str>()?; // platform chat id
        w.passthrough::<Vec3>()?; // position
        w.passthrough::<Vec3>()?; // velocity
        w.passthrough::<Vec2>()?; // rotation
        w.passthrough::<FloatLe>()?; // y head rotation
        self.item(w, direction)?; // carried item
        w.passthrough::<VarInt>()?; // player game type
        self.rewrite_actor_data(w, direction)
    }
```

```rust
    /// Attach every handler to a step, in both directions.
    ///
    /// The source project only rewrites clientbound. `LevelSoundEvent` is
    /// bidirectional in Bedrock, though, so a client-originated sound would
    /// arrive at the server carrying the client's numbering and be read as some
    /// other sound. Registering both directions costs one extra handler and
    /// closes that hole.
    pub fn register(self, mut step: Translator) -> Translator {
        if !self.skip_level_sound_event {
            for direction in [Direction::Clientbound, Direction::Serverbound] {
                step = step.register(direction, ids::LEVEL_SOUND_EVENT, move |w, _| {
                    self.level_sound_event(w, direction)
                });
            }
        }
        // The spawn and metadata packets are clientbound only: a client never
        // tells the server what an entity's metadata is.
        step = step
            .clientbound(ids::SET_ACTOR_DATA, move |w, _| {
                self.set_actor_data(w, Direction::Clientbound)
            })
            .clientbound(ids::ADD_ACTOR, move |w, _| {
                self.add_actor(w, Direction::Clientbound)
            })
            .clientbound(ids::ADD_ITEM_ACTOR, move |w, _| {
                self.add_item_actor(w, Direction::Clientbound)
            })
            .clientbound(ids::ADD_PLAYER, move |w, _| {
                self.add_player(w, Direction::Clientbound)
            });
        step
    }
}
```
