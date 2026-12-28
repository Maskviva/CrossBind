use crate::PacketWrapper;
use bedrock_protocol::prelude::*;

use crate::connection::ConnState;
use crate::packet_ids::ids;
use crate::translator::Translator;
use crate::versions;

fn handshake(w: &mut PacketWrapper, state: &mut ConnState) -> Result<()> {
    let client_protocol = w.read::<IntBe>()? as u32;
    if !state.is_identified() {
        state.identify(client_protocol);
        state.notices.push(format!(
            "client connected as {}, server speaks {}",
            state.describe_client(),
            versions::describe(state.server_protocol)
        ));
    }
    w.write::<IntBe>(state.server_protocol as i32);
    Ok(())
}

fn log_packet_violation(w: &mut PacketWrapper, state: &mut ConnState) -> Result<()> {
    let violation_type = w.passthrough::<VarInt>()?;
    let severity = w.passthrough::<VarInt>()?;
    let offending = w.passthrough::<VarInt>()?;
    let context = w.passthrough::<Str>()?;
    let offending_id = offending.clamp(0, u16::MAX as i32) as u16;
    state.notices.push(format!(
        "packet violation reported for {}: type={violation_type} severity={severity} context={context:?}",
        crate::packet_ids::label(offending_id),
    ));
    if crate::diag::enabled() {
        if let Some((last_id, raw, rewritten)) = &state.last_serverbound {
            let hex = |bytes: &[u8]| -> String {
                let cap = bytes.len().min(256);
                let mut s = String::with_capacity(cap * 2 + 3);
                for b in &bytes[..cap] {
                    use std::fmt::Write;
                    let _ = write!(s, "{b:02x}");
                }
                if bytes.len() > cap {
                    s.push_str("...");
                }
                s
            };
            match rewritten {
                Some(out) => state.notices.push(format!(
                    "diag last serverbound id={last_id} {} [rewritten {} B -> {} B] in={} out={}",
                    crate::packet_ids::label(*last_id),
                    raw.len(),
                    out.len(),
                    hex(raw),
                    hex(out),
                )),
                None => state.notices.push(format!(
                    "diag last serverbound id={last_id} {} [forwarded {} B] in={}",
                    crate::packet_ids::label(*last_id),
                    raw.len(),
                    hex(raw),
                )),
            }
        }
    }
    Ok(())
}

pub fn create(server_protocol: u32) -> Translator {
    Translator::new("base", server_protocol, 0)
        .serverbound(ids::REQUEST_NETWORK_SETTINGS, handshake)
        .serverbound(ids::LOGIN, handshake)
        .clientbound(ids::PACKET_VIOLATION_WARNING, log_packet_violation)
        .serverbound(ids::PACKET_VIOLATION_WARNING, log_packet_violation)
}
