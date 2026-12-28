use crate::PacketWrapper;
use bedrock_protocol::prelude::*;

fn strings(w: &mut PacketWrapper) -> Result<usize> {
    w.passthrough_each(|w| w.passthrough::<Str>().map(drop))
}

pub(super) fn available(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    let values = strings(w)?;
    let width = EnumIndexWidth::for_table_size(values);
    strings(w)?;
    strings(w)?;
    w.passthrough_each(|w| {
        let item = if newer {
            read_command_enum_v860(w.reader(), width)?
        } else {
            w.read::<CommandEnumV898>()?
        };
        if item.values.iter().any(|&v| v as usize >= values) {
            return Err(Error::Invalid("command enum index outside value table"));
        }
        if newer {
            w.write::<CommandEnumV898>(item);
        } else {
            write_command_enum_v860(w.writer(), &item, width);
        }
        Ok(())
    })?;
    w.passthrough_each(|w| {
        if newer {
            w.map::<CommandSubcommandV860, CommandSubcommandV898>()?;
        } else {
            let sub = w.read::<CommandSubcommandV898>()?;
            if sub.values.iter().any(|&(a, b)| a.max(b) > u16::MAX as u32) {
                return Err(Error::Invalid("command subcommand value exceeds u16"));
            }
            w.write::<CommandSubcommandV860>(sub);
        }
        Ok(())
    })?;
    w.passthrough_each(|w| {
        if newer {
            w.map::<CommandDefinitionV860, CommandDefinitionV898>()?;
        } else {
            let def = w.read::<CommandDefinitionV898>()?;
            if def.subcommand_indices.iter().any(|&v| v > u16::MAX as u32) {
                return Err(Error::Invalid("command subcommand offset exceeds u16"));
            }
            w.write::<CommandDefinitionV860>(def);
        }
        Ok(())
    })?;
    w.passthrough_each(|w| w.passthrough::<SoftEnumCodec>().map(drop))?;
    w.passthrough_each(|w| w.passthrough::<CommandConstraintCodec>().map(drop))?;
    if w.has_remaining() {
        return Err(Error::Invalid("trailing available commands"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modern(index: u32, value: u32, offset: u32) -> Vec<u8> {
        let mut w = Writer::new();
        w.write_count(1);
        w.write_string("value");
        w.write_count(1);
        w.write_string("run");
        w.write_count(0);
        w.write_count(1);
        CommandEnumV898::write(
            &mut w,
            &CommandEnum {
                name: "enum".into(),
                values: vec![index],
            },
        );
        w.write_count(1);
        CommandSubcommandV898::write(
            &mut w,
            &CommandSubcommand {
                name: "sub".into(),
                values: vec![(0, value)],
            },
        );
        w.write_count(1);
        CommandDefinitionV898::write(
            &mut w,
            &CommandDefinition {
                name: "cmd".into(),
                description: "description".into(),
                flags: 1,
                permission: 2,
                alias_index: -1,
                subcommand_indices: vec![offset],
                overloads: vec![CommandOverload {
                    chaining: true,
                    parameters: vec![CommandParameter {
                        name: "parameter".into(),
                        symbol: 0x100001,
                        optional: false,
                        options: 4,
                    }],
                }],
            },
        );
        w.write_count(1);
        SoftEnumCodec::write(
            &mut w,
            &SoftEnum {
                name: "soft".into(),
                values: vec!["s".into()],
            },
        );
        w.write_count(1);
        CommandConstraintCodec::write(
            &mut w,
            &CommandConstraint {
                value_index: 0,
                enum_index: 0,
                constraints: vec![1, 2],
            },
        );
        w.into_vec()
    }

    #[test]
    fn variable_command_indices_and_permissions_round_trip() {
        let bytes = modern(0, 65535, 0);
        let mut w = PacketWrapper::new(&bytes);
        available(&mut w, false).unwrap();
        let old = w.finish();
        assert!(old.len() < bytes.len());
        let mut w = PacketWrapper::new(&old);
        available(&mut w, true).unwrap();
        assert_eq!(w.finish(), bytes);
    }

    #[test]
    fn malformed_commands_cannot_truncate_indices() {
        for bad in [modern(256, 0, 0), modern(0, 65536, 0), modern(0, 0, 65536)] {
            assert!(available(&mut PacketWrapper::new(&bad), false).is_err());
        }
        let bytes = modern(0, 7, 0);
        for len in 0..bytes.len() {
            assert!(available(&mut PacketWrapper::new(&bytes[..len]), false).is_err());
        }
    }
}
