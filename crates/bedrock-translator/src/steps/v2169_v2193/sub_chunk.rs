use crate::PacketWrapper;
use bedrock_protocol::prelude::*;

pub(super) fn convert(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    w.passthrough::<Bool>()?;
    w.passthrough::<VarInt>()?;
    for _ in 0..3 {
        w.passthrough::<IntLe>()?;
    }
    w.passthrough_each(|w| {
        let header = w.reader().read_bytes(4)?;
        w.writer().write_bytes(header);
        if w.passthrough::<Bool>()? {
            let n = w.reader().read_count()?;
            let payload = w.reader().read_bytes(n)?;
            w.writer().write_count(n);
            w.writer().write_bytes(payload);
        }
        for _ in 0..2 {
            w.passthrough::<Byte>()?;
            if !w.passthrough::<Bool>()? {
                continue;
            }
            for _ in 0..16 {
                if newer {
                    w.write::<UVarInt>(16);
                } else if w.read::<UVarInt>()? != 16 {
                    return Err(Error::Invalid("invalid height map row width"));
                }
                let row = w.reader().read_bytes(16)?;
                w.writer().write_bytes(row);
            }
        }
        w.passthrough::<Optional<UInt64Le>>()?;
        Ok(())
    })?;
    if w.has_remaining() {
        return Err(Error::Invalid("trailing sub-chunk bytes"));
    }
    Ok(())
}
