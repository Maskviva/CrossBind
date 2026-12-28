# `bedrock-protocol/src/base.rs`

## Overview

The always-on step: version detection and login rewriting.

Without this nothing else runs. BDS compares the protocol number in
`RequestNetworkSettings` and `Login` against its own and disconnects on a
mismatch before any gameplay packet exists — so the very first thing a
translator must do is note what the client really is and then tell BDS what
it wants to hear.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
/// `RequestNetworkSettings`: record the client's protocol, then present the
/// server's own.
///
/// This is the earliest packet in the handshake and the only place the client's
/// version is knowable before encryption and compression are negotiated.
fn detect_client_protocol(w: &mut PacketWrapper, state: &mut ConnState) -> Result<()> {
    // Big-endian, unlike essentially every other integer in the protocol.
    let client_protocol = w.read::<IntBe>()?;
    w.write::<IntBe>(state.server_protocol as i32);
```

```rust
/// `Login`: the same substitution, on the packet BDS actually validates.
fn rewrite_login(w: &mut PacketWrapper, state: &mut ConnState) -> Result<()> {
    let client_protocol = w.read::<IntBe>()?;
    w.write::<IntBe>(state.server_protocol as i32);
    // A client that skipped RequestNetworkSettings (older handshake flow) still
    // announces itself here, so this doubles as a fallback detection point.
    if state.client_protocol == 0 {
        state.client_protocol = client_protocol as u32;
    }
    Ok(())
}
```

```rust
/// `PacketViolationWarning`: surface a parse failure reported by either side.
///
/// Forwarded unchanged. This is the single most useful diagnostic when a
/// translation is subtly wrong: whichever end could not parse a packet names
/// it, which points straight at the handler that produced it. Registered in
/// both directions because both ends send it — the client when a clientbound
/// rewrite is malformed, BDS when a serverbound one is.
fn log_packet_violation(w: &mut PacketWrapper, state: &mut ConnState) -> Result<()> {
    let violation_type = w.passthrough::<VarInt>()?;
    let severity = w.passthrough::<VarInt>()?;
    let offending = w.passthrough::<VarInt>()?;
    let context = w.passthrough::<Str>()?;
    state.notices.push(format!(
        "packet violation reported for {}: type={violation_type} severity={severity} context={context:?}",
        crate::packet_ids::label(offending.clamp(0, u16::MAX as i32) as u16),
    ));
    Ok(())
}
```
