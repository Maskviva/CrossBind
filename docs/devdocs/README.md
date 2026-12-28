# devdocs

Documentation extracted from the last commented revision of this tree (the one delivered right after `PlayerList` was implemented), before all comments were removed from `crates/` at request. Source stays clean and compiles the same either way; the design rationale, the wire-format notes, and the "why this and not the obvious thing" reasoning live here instead.

Each page mirrors one `.rs` file: a `## Overview` pulled from that file's module-level `//!` doc comment (rendered as prose, unedited except for the `Endweave` → `Crossbind` rename to match the current crate names), followed by `## Annotated source` — every blank-line-delimited chunk of the original file that carried a comment, shown verbatim with the comment still attached. Chunks with no commentary at all are left out; read the actual source in `crates/` for those.

**Two pages were hand-corrected, not just extracted**, because the comment they were built from documented something that turned out to be wrong:

- [`bedrock-protocol/pipeline.md`](bedrock-protocol/pipeline.md) — the packet trace used to default **on**, on the theory that a flag nobody remembers to set is as good as no diagnostic. That traded a discoverability problem for a worse one (every server pays the logging cost by default), so it is opt-in again: `CROSSBIND_TRACE=1` turns it on, unset or `=0` leaves it off. The old rationale is replaced, not appended, so this page does not read as self-contradictory.
- [`bedrock-protocol/versions.md`](bedrock-protocol/versions.md) and [`bedrock-protocol/steps/v859_v860.md`](bedrock-protocol/steps/v859_v860.md) — protocols 898/860/859 were labelled "1.25.60"/"1.25.50"/"1.25.40", versions that do not exist. gophertunnel's real commit history runs 1.18 → 1.19 → 1.20 → 1.21.x (up to 1.21.130) → 1.26.0, with no 1.25.x anywhere in it. Every label below 924 was corrected against that history; see `versions.md` for the full corrected table and how the wrong one got there.

## bedrock-codec — wire format, reader/writer, field types

| File | What it covers |
|---|---|
| [`lib.md`](bedrock-codec/lib.md) | Bedrock protocol wire format: a reader, a writer, and a field type system. |
| [`reader.md`](bedrock-codec/reader.md) | Cursor over a packet body. |
| [`wrapper.md`](bedrock-codec/wrapper.md) | [`PacketWrapper`] — read/transform/write over a single packet body. |
| [`writer.md`](bedrock-codec/writer.md) | Append-only output buffer. Mirrors [`crate::Reader`] method for method. |
| [`types/actor_data.md`](bedrock-codec/types/actor_data.md) | `SynchedActorData` (entity metadata) lists. |
| [`types/commands.md`](bedrock-codec/types/commands.md) | `AvailableCommands`, `CommandRequest` and `CommandOutput` types. |
| [`types/enums.md`](bedrock-codec/types/enums.md) | Protocol enum values that translation logic actually branches on. |
| [`types/gameplay.md`](bedrock-codec/types/gameplay.md) | Game rules and experiments — the two variable-shaped blocks inside |
| [`types/item.md`](bedrock-codec/types/item.md) | Item stack descriptors. |
| [`types/level_settings.md`](bedrock-codec/types/level_settings.md) | `LevelSettings` — the large flat struct at the head of `StartGame`. |
| [`types/mod.md`](bedrock-codec/types/mod.md) | Field types, grouped by what they describe. |
| [`types/nbt.md`](bedrock-codec/types/nbt.md) | Bedrock **network** NBT. |
| [`types/primitives.md`](bedrock-codec/types/primitives.md) | Scalar and small-composite field types. |

## bedrock-protocol — version registry, packet ids, translation steps

| File | What it covers |
|---|---|
| [`base.md`](bedrock-protocol/base.md) | The always-on step: version detection and login rewriting. |
| [`connection.md`](bedrock-protocol/connection.md) | Per-connection translation state. |
| [`direction.md`](bedrock-protocol/direction.md) | Packet travel direction. |
| [`lib.md`](bedrock-protocol/lib.md) | Cross-version Bedrock protocol translation. |
| [`manager.md`](bedrock-protocol/manager.md) | Builds the translation chains, once, at startup. |
| [`mapping.md`](bedrock-protocol/mapping.md) | Numeric ID shifting between adjacent versions. |
| [`packet_ids.md`](bedrock-protocol/packet_ids.md) | Bedrock packet IDs. |
| [`pipeline.md`](bedrock-protocol/pipeline.md) | Runs one packet through a chain of translation steps. |
| [`sound_events.md`](bedrock-protocol/sound_events.md) | Auto-generated from Crossbind `sound_event_map.py`. Do not edit by hand. |
| [`translator.md`](bedrock-protocol/translator.md) | One translation step: a single hop between two adjacent protocol versions. |
| [`versions.md`](bedrock-protocol/versions.md) | Protocol version registry. |
| [`rewriter/actor_event.md`](bedrock-protocol/rewriter/actor_event.md) | `ActorEvent` ids. |
| [`rewriter/mod.md`](bedrock-protocol/rewriter/mod.md) | Reusable rewriters: the remapping that repeats across every version step. |
| [`rewriter/sound.md`](bedrock-protocol/rewriter/sound.md) | `LevelSoundEvent` ids and the entity metadata that embeds them. |
| [`steps/crafting_data_v2168.md`](bedrock-protocol/steps/crafting_data_v2168.md) | `CraftingData` (52) across the v1001 / v2168 boundary. |
| [`steps/item_stack_v2168.md`](bedrock-protocol/steps/item_stack_v2168.md) | `ItemStackRequest` (147) and `ItemStackResponse` (148) across the v1001 / |
| [`steps/mod.md`](bedrock-protocol/steps/mod.md) | Version-to-version translation steps. |
| [`steps/player_list_v2168.md`](bedrock-protocol/steps/player_list_v2168.md) | `PlayerList` (63) across the v1001 / v2168 boundary. |
| [`steps/set_score_v2168.md`](bedrock-protocol/steps/set_score_v2168.md) | `SetScore` (108) and `SetScoreboardIdentity` (112) across the v1001 / v2168 boundary — the sidebar packets. |
| [`steps/v2225_v2259.md`](bedrock-protocol/steps/v2225_v2259.md) | v2225 (1.26.60) <-> v2259 (1.26.70). |
| [`steps/v2193_v2225.md`](bedrock-protocol/steps/v2193_v2225.md) | v2193 (1.26.50/51) <-> v2225 (1.26.60). |
| [`steps/v2169_v2193.md`](bedrock-protocol/steps/v2169_v2193.md) | v2169 (1.26.45) <-> v2193 (1.26.50/51). |
| [`steps/v1001_v2168.md`](bedrock-protocol/steps/v1001_v2168.md) | v1001 (1.26.30) <-> v2168 (1.26.40). |
| [`steps/v859_v860.md`](bedrock-protocol/steps/v859_v860.md) | v859 (1.21.120) <-> v860 (1.21.124). |
| [`steps/v860_v898.md`](bedrock-protocol/steps/v860_v898.md) | v860 (1.21.124) <-> v898 (1.21.130). |
| [`steps/v898_v924.md`](bedrock-protocol/steps/v898_v924.md) | v898 (1.21.130) <-> v924 (1.26.0). |
| [`steps/v924_v944.md`](bedrock-protocol/steps/v924_v944.md) | v924 (1.26.0) <-> v944 (1.26.10). |
| [`steps/v944_v975.md`](bedrock-protocol/steps/v944_v975.md) | v944 (1.26.10) <-> v975 (1.26.20). |
| [`steps/v975_v1001.md`](bedrock-protocol/steps/v975_v1001.md) | v975 (1.26.20) <-> v1001 (1.26.30). |

## crossbind-mod — the LeviLamina loader glue

| File | What it covers |
|---|---|
| [`lib.md`](crossbind-mod/lib.md) | Crossbind — cross-version protocol adaptation for LeviLamina. |
| [`native_and_logging.md`](crossbind-mod/native_and_logging.md) | 纯 Rust Pier `native_detour` 原生协商、入站改写与零依赖日志配置架构。 |
