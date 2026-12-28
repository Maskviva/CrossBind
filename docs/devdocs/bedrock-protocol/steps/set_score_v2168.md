# `bedrock-protocol/src/steps/set_score_v2168.rs`

## Overview

`SetScore` (108) and `SetScoreboardIdentity` (112) across the v1001 / v2168
boundary.

This is the packet a sidebar is made of. `SetDisplayObjective` (107) draws the
title and `SetScore` draws every line under it, so dropping 108 alone produces
a scoreboard that shows its title and nothing else — which is exactly the
symptom this module exists to remove. A 1.26.20 server and a 1.26.20 client
show the full board; the same server with a 1.26.40 client showed the title
only, because the chain 975 → 1001 → 2168 forwarded 107 untouched and
cancelled 108 at the last hop.

### What 1.26.40 actually did

Settled against EndstoneMC/bedrock-protocol, a version-aware schema plus golden byte
vectors generated from gophertunnel (v1001) and CloudburstMC Bedrock_v2168. Not a guess
any more.

**v1001** (confirmed field for field against a live capture as well):

```text
u8       ScorePacketType        0 Change, 1 Remove
uvarint  count
per entry:
  varint64 ScoreboardID
  string   ObjectiveName
  i32      Score                 fixed, little-endian
  if Change:
    u8     IdentityDefinition::Type   1 Player, 2 Entity, 3 FakePlayer
    Player/Entity: varint64        FakePlayer: string
```

**v2168** — the packet-level type byte is gone and each entry became a Cereal variant.
The part that made every guess fail is the second field: the discriminator is
**restated as a name-coded string**, not as a byte.

```text
uvarint  count
per entry:
  uvarint32 variant        0 Remove, 1 ChangePlayer, 2 ChangeEntity, 3 ChangeFakePlayer
  string    action         "Remove" / "ChangePlayer" / "ChangeEntity" / "ChangeFakePlayer"
  varint64  ScoreboardID
  variant 0 Remove:            bool present, [string ObjectiveName]   -- no Score at all
  variant 1 ChangePlayer:      string ObjectiveName, i32 Score, varint64 PlayerID
  variant 2 ChangeEntity:      string ObjectiveName, i32 Score, varint64 EntityID
  variant 3 ChangeFakePlayer:  string ObjectiveName, i32 Score, string FakePlayerName
```

BDS lower-cases the name before looking it up, so the casing is free; the reader here
accepts any casing and rejects a name that disagrees with its variant index.

Two consequences for translation. A v2168 list can mix removals and changes while v1001
has one action byte for the whole packet, so a mixed list going down is cancelled. And a
v2168 removal may omit its objective name, which v1001 cannot express — that is cancelled
too. Going up is always possible: a removal writes `present = true`, and the Remove
variant's missing Score is simply not written (coming back down it is restored as 0,
which is what the field carries in practice).

### What the five wrong guesses cost, and why

Five shapes were tried against a live 1.26.40 client before the reference turned up:
`passthrough`, and four framings built on `uvarint variant + u8 legacy byte` — the pattern
`PlayerList` and `SynchedActorData` use at this boundary. All five wrote **one byte** where
the wire wants a 7-to-17-byte string, so every one of them desynchronised at the first
entry. Four crashed the client; the fifth was the one that did not:

`empty-count` sent the header with an empty entry list — a single `0x00` — and the client
**lived**, played for six seconds and left normally. That one connection proved the header
is count-first with no type byte, which is exactly what the schema says. It is the only
rung that returned a usable bit, and it did so because it could not reach the field that
was wrong. When the oracle is a client that reads a bad packet quietly and crashes when the
HUD comes up, a probe that cannot reach the unknown is worth more than four that can.

The generalisable mistake: the boundary's Cereal variants were assumed to follow one
pattern because two other packets did. `PlayerList` restates its discriminator as a byte;
`SetScore` restates it as a name. Same mechanism, different spelling, and nothing in the
other packets said which.

### `SetScoreboardIdentity` (112)

Same shape, one fewer field: `u8` type (0 Update / 1 Remove), count, then
`Varint64 ScoreboardID` and, for Update, `Varint64 EntityUniqueID`. It rides
the same setting because it moves for the same reason. A fake-player sidebar
does not use it — it maps scoreboard ids onto real players — so it is not what
to watch when testing the rungs.

### If none of the five works

Then the entry body itself moved, not just its framing, and the next step is
a capture rather than another rung: run with `CROSSBIND_TRACE=1`, take a
1.26.40 client against a native 1.26.40 server, and read a real `SetScore`
off the wire. Do not add a sixth guess.
