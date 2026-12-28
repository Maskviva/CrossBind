# `bedrock-protocol/src/mapping.rs`

## Overview

Numeric ID shifting between adjacent versions.

When a version inserts values into the middle of an enum — new sounds, a new
actor event, new note-block instruments — every value above the insertion
point shifts. [`IdShift`] describes one such insertion and remaps in both
directions.

### Why an insertion, not a table

A full old-id -> new-id map for `LevelSoundEvent` would be ~600 entries per
version pair, in both directions, across five pairs. The insertion point and
the count are the only real information; the rest is arithmetic. Every
insertion this crate handles has turned out to be a single contiguous run,
which is not a coincidence — that is how enums grow when the tail is a
sentinel like `Undefined`.

Non-contiguous insertions would be composed from several [`IdShift`]s
applied in descending order of `insert_at`.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
/// A contiguous run of values inserted by the newer version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdShift {
    /// First inserted id, numbered as the **newer** version numbers it.
    ///
    /// For sound events this is also the older version's `Undefined` sentinel:
    /// new sounds are appended just before it, so it doubles as the natural
    /// landing spot for a value the older version has never heard of.
    pub insert_at: u32,
    /// How many ids were inserted.
    pub count: u32,
}
```

```rust
    /// Older id -> newer id. Total: every old value exists in the new version.
    pub fn up(&self, id: u32) -> u32 {
        if id >= self.insert_at {
            id + self.count
        } else {
            id
        }
    }
```

```rust
    /// Newer id -> older id.
    ///
    /// Values inside the inserted range collapse onto `insert_at`, which for a
    /// sound table is the older version's `Undefined`. Substituting the
    /// sentinel keeps the packet well-formed at the cost of one wrong sound;
    /// forwarding the raw id would name a completely unrelated sound, which is
    /// both worse and much harder to trace back.
    pub fn down(&self, id: u32) -> u32 {
        if id >= self.insert_at + self.count {
            id - self.count
        } else if id >= self.insert_at {
            self.insert_at
        } else {
            id
        }
    }
```

```rust
    /// Lossy downgrade: collapse *everything* at or above `insert_at`.
    ///
    /// For enums where the older version cannot represent any of the newer
    /// values, not merely the inserted run.
    pub fn cap(&self, id: u32) -> u32 {
        if id >= self.insert_at {
            self.insert_at
        } else {
            id
        }
    }
}
```

```rust
/// Everything that shifts across one version boundary.
///
/// Fields are `Option` where a boundary leaves that enum alone, so a step
/// declares only what actually moved.
#[derive(Debug, Clone)]
pub struct MappingData {
    /// `LevelSoundEvent` ids.
    pub sound: IdShift,
    /// The `ActorDataIDs` key whose value is a sound event id, and therefore
    /// has to be remapped with `sound` wherever entity metadata appears.
    pub actor_data_sound_key: u32,
    /// `ActorEvent` ids.
    pub actor_event: Option<IdShift>,
    /// `NoteBlockInstrument` ids.
    pub note_instrument: Option<IdShift>,
    /// Metadata keys the older version has no slot for; filtered out entirely
    /// when downgrading.
    pub dropped_actor_data_keys: &'static [u32],
}
```

```rust
    // 12 sounds inserted at 566, the shape of the v860 <-> v898 boundary.
    const SOUND: IdShift = IdShift::inserted(12, 566);
```

```rust
    #[test]
    fn every_old_value_survives_a_round_trip() {
        // This is the property that matters: upgrading then downgrading must be
        // the identity, or sounds drift by one every time a packet crosses two
        // steps of a chain.
        for old in 0..1200u32 {
            assert_eq!(SOUND.down(SOUND.up(old)), old, "old id {old} did not survive");
        }
    }
```

```rust
    #[test]
    fn chained_shifts_compose() {
        // 860 -> 898 -> 924, the real numbers. A v860 sound must reach v924
        // unchanged in meaning and come back the same.
        let a = IdShift::inserted(12, 566); // 860 <-> 898
        let b = IdShift::inserted(19, 578); // 898 <-> 924
        for old in 0..1200u32 {
            let up = b.up(a.up(old));
            assert_eq!(a.down(b.down(up)), old);
        }
    }
```

```rust
    #[test]
    fn cap_is_lossier_than_down() {
        let shift = IdShift::inserted(4, 16);
        assert_eq!(shift.down(20), 16);
        assert_eq!(shift.cap(20), 16);
        assert_eq!(shift.down(21), 17);
        assert_eq!(shift.cap(21), 16); // cap collapses everything above
    }
}
```
