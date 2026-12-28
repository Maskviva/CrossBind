# `bedrock-protocol/src/versions.rs`

## Overview

Protocol version registry.

Two separate things live here, and conflating them is how a translator ends
up claiming support it does not have:

* [`VERSIONS`] — every protocol number this crate can *name*. Used for logs
  and for telling a rejected player which version they are on. Knowing that
  protocol 729 is "1.21.30" requires no wire-format knowledge at all.
* [`is_translatable`] — the protocols this crate can actually *translate*,
  which is a much smaller set and is determined by which translation steps
  exist in [`crate::steps`].

The gap between the two is deliberate and visible. A player on 1.21.2 gets
"1.21.2 is recognised but not supported" instead of a silent corruption.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
/// A named protocol version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Version {
    pub protocol: u32,
    /// Canonical Minecraft version, e.g. "1.21.130".
    pub name: &'static str,
}
```

```rust
/// Every protocol number with a known Minecraft version, newest first.
///
/// Below 924, this used to be sourced from GlacieTeam/ProtocolLib's published
/// tables, and it was wrong — it labelled 898/860/859 as "1.25.60"/"1.25.50"/
/// "1.25.40", versions that do not exist. gophertunnel's own commit history
/// (`minecraft/protocol/info.go`, one commit per protocol bump) is the
/// authoritative source everywhere else in this crate, and it says the real
/// line is 1.18 → 1.19 → 1.20 → 1.21.x (all the way to 1.21.130) → 1.26.0,
/// with nothing numbered 1.25 anywhere in it. Every entry below was corrected
/// against that history directly. Entries below the translatable range exist
/// only so the mod can name what it is refusing.
pub const VERSIONS: &[Version] = &[
    Version { protocol: 2168, name: "1.26.40" },
    Version { protocol: 1001, name: "1.26.30" },
    Version { protocol: 975, name: "1.26.20" },
    Version { protocol: 944, name: "1.26.10" },
    Version { protocol: 924, name: "1.26.0" },
    Version { protocol: 898, name: "1.21.130" },
    Version { protocol: 860, name: "1.21.124" },
    Version { protocol: 859, name: "1.21.120" },
    Version { protocol: 844, name: "1.21.111" },
    Version { protocol: 827, name: "1.21.100" },
    Version { protocol: 819, name: "1.21.93" },
    Version { protocol: 818, name: "1.21.90" },
    Version { protocol: 800, name: "1.21.80" },
    Version { protocol: 786, name: "1.21.70" },
    Version { protocol: 776, name: "1.21.60" },
    Version { protocol: 766, name: "1.21.50" },
    Version { protocol: 748, name: "1.21.40" },
    Version { protocol: 729, name: "1.21.30" },
];
```

```rust
/// The protocols [`crate::steps`] provides translation for.
///
/// Every entry here is backed by translation steps in both directions to its
/// neighbours, so any pair in this list can talk to any other by chaining.
pub const TRANSLATABLE: &[u32] = &[859, 860, 898, 924, 944, 975, 1001, 2168];
```

```rust
/// A human-readable label, always non-empty.
pub fn describe(protocol: u32) -> String {
    match name_of(protocol) {
        Some(name) => format!("{name} (protocol {protocol})"),
        None => format!("protocol {protocol}"),
    }
}
```

```rust
/// The newest translatable protocol at or below `protocol`.
///
/// Not currently used to pick a fallback — a nearby version is emphatically not
/// a compatible one — but it makes for a far more useful error message than
/// "unsupported": "the closest supported version is 1.26.10" tells a player
/// what to actually install.
pub fn nearest_translatable_below(protocol: u32) -> Option<u32> {
    TRANSLATABLE
        .iter()
        .copied()
        .filter(|candidate| *candidate <= protocol)
        .max()
}
```
