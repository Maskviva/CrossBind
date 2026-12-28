use crate::PacketWrapper;
use bedrock_protocol::prelude::*;

pub(super) fn managed_chat(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    crate::convert::level::header(w)?;
    w.passthrough::<LevelSettingsV2225>()?;
    crate::convert::level::translated_body(w)?;
    let r = w.reader();
    let start = r.position();
    let join = r.read_bool()?;
    if join {
        if r.read_bool()? {
            Uuid::read(r)?;
            r.read_string()?;
            Optional::<Uuid>::read(r)?;
            Optional::<Str>::read(r)?;
            r.read_string()?;
            Optional::<Uuid>::read(r)?;
            Optional::<Str>::read(r)?;
            Optional::<Str>::read(r)?;
        }
        if r.read_bool()? {
            r.read_string()?;
            r.read_string()?;
        }
        if r.read_bool()? {
            Optional::<Str>::read(r)?;
        }
    }
    let data = r.bytes_from(start);
    w.writer().write_bytes(data);
    if join {
        if newer {
            w.write::<Optional<Bool>>(None);
        } else {
            w.read::<Optional<Bool>>()?;
        }
    }
    for _ in 0..4 {
        w.passthrough::<Str>()?;
    }
    if w.has_remaining() {
        return Err(Error::Invalid("trailing join information"));
    }
    Ok(())
}
