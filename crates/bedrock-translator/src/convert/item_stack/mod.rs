use crate::PacketWrapper;
mod action;
mod descriptor;
mod registry;
mod response;

pub(crate) use registry::*;
pub(crate) use response::*;

#[cfg(test)]
mod tests;

use action::{action, ActionOutcome};
use bedrock_protocol::prelude::*;
#[cfg(test)]
use std::collections::HashMap;

use crate::{item_remap::Hop, ConnState};

pub(crate) fn requests(w: &mut PacketWrapper, s: &ConnState, h: Hop) -> Result<()> {
    w.passthrough_each(|w| one_request(w, s, h))?;
    Ok(())
}

pub(crate) fn one_request(w: &mut PacketWrapper, s: &ConnState, h: Hop) -> Result<()> {
    let mut out = Writer::new();
    let ctx = Request { s, h };
    if !request(w.reader(), &mut out, &ctx)? {
        return Err(Error::Invalid("unsupported stack request"));
    }
    w.writer().write_bytes(out.as_slice());
    Ok(())
}

struct Request<'a> {
    s: &'a ConnState,
    h: Hop,
}

impl Request<'_> {
    fn name(&self, id: i32) -> Option<&str> {
        self.h.source_name(self.s, id)
    }
    fn id(&self, name: &str) -> Option<i32> {
        self.h.target_id(self.s, name)
    }
}

fn request(r: &mut Reader<'_>, out: &mut Writer, ctx: &Request<'_>) -> Result<bool> {
    out.write_varint(r.read_varint()?);
    let count = r.read_count()?;
    out.write_count(count);
    for _ in 0..count {
        if action(r, out, ctx)? == ActionOutcome::Blocked {
            return Ok(false);
        }
    }
    let filters = r.read_count()?;
    out.write_count(filters);
    for _ in 0..filters {
        Str::write(out, &Str::read(r)?);
    }
    out.write_i32_le(r.read_i32_le()?);
    Ok(true)
}

#[cfg(test)]
fn item_stack_request(
    w: &mut PacketWrapper,
    up: bool,
    names: &HashMap<String, i32>,
    ids: &HashMap<i32, String>,
) -> Result<bool> {
    let (from, to) = if up { (1001, 2168) } else { (2168, 1001) };
    let mut state = ConnState::new(1001);
    state.item_ids = names.clone();
    state.item_names = ids.clone();
    state.registry_received = true;
    state.creative.offered.insert(755);
    let ctx = Request {
        s: &state,
        h: Hop {
            from,
            to,
            direction: crate::Direction::Serverbound,
        },
    };
    let mut out = Writer::new();
    let n = w.reader().read_count()?;
    out.write_count(n);
    for _ in 0..n {
        if !request(w.reader(), &mut out, &ctx)? {
            return Ok(false);
        }
    }
    w.writer().write_bytes(out.as_slice());
    Ok(true)
}
