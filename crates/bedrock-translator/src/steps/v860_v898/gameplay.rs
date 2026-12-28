use crate::PacketWrapper;
use bedrock_protocol::prelude::*;

pub(super) fn mob_effect_add_ambient(
    w: &mut PacketWrapper,
    _: &mut crate::connection::ConnState,
) -> Result<()> {
    w.passthrough::<UVarInt64>()?;
    w.passthrough::<Byte>()?;
    w.passthrough::<VarInt>()?;
    w.passthrough::<VarInt>()?;
    w.passthrough::<Bool>()?;
    w.passthrough::<VarInt>()?;
    w.passthrough::<UVarInt64>()?;
    w.write::<Bool>(false);
    Ok(())
}

pub(super) fn mob_effect_drop_ambient(
    w: &mut PacketWrapper,
    _: &mut crate::connection::ConnState,
) -> Result<()> {
    w.passthrough::<UVarInt64>()?;
    w.passthrough::<Byte>()?;
    w.passthrough::<VarInt>()?;
    w.passthrough::<VarInt>()?;
    w.passthrough::<Bool>()?;
    w.passthrough::<VarInt>()?;
    w.passthrough::<UVarInt64>()?;
    w.read::<Bool>()?;
    Ok(())
}

pub(super) fn animate_add_data(
    w: &mut PacketWrapper,
    _: &mut crate::connection::ConnState,
) -> Result<()> {
    w.passthrough::<VarInt>()?;
    w.passthrough::<UVarInt64>()?;
    w.write::<FloatLe>(0.0);
    Ok(())
}

pub(super) fn animate_drop_data(
    w: &mut PacketWrapper,
    _: &mut crate::connection::ConnState,
) -> Result<()> {
    w.passthrough::<VarInt>()?;
    w.passthrough::<UVarInt64>()?;
    w.read::<FloatLe>()?;
    Ok(())
}

pub(super) fn interact_add_position(
    w: &mut PacketWrapper,
    _: &mut crate::connection::ConnState,
) -> Result<()> {
    use bedrock_protocol::types::enums::interact_action as ia;
    let action = w.passthrough::<Byte>()?;
    w.passthrough::<UVarInt64>()?;
    if action == ia::INTERACT_UPDATE || action == ia::STOP_RIDING {
        w.passthrough::<Vec3>()?;
    } else if action == ia::OPEN_INVENTORY {
        w.write::<Vec3>((0.0, 0.0, 0.0));
    }
    Ok(())
}

pub(super) fn interact_drop_position(
    w: &mut PacketWrapper,
    _: &mut crate::connection::ConnState,
) -> Result<()> {
    use bedrock_protocol::types::enums::interact_action as ia;
    let action = w.passthrough::<Byte>()?;
    w.passthrough::<UVarInt64>()?;
    if action == ia::INTERACT_UPDATE || action == ia::STOP_RIDING {
        w.passthrough::<Vec3>()?;
    } else if action == ia::OPEN_INVENTORY {
        w.read::<Vec3>()?;
    }
    Ok(())
}

pub(super) fn remove_behaviour_packs(
    w: &mut PacketWrapper,
    _: &mut crate::ConnState,
) -> Result<()> {
    w.passthrough::<Bool>()?;
    for _ in 0..w.reader().read_count()? {
        for _ in 0..3 {
            w.read::<Str>()?;
        }
    }
    Ok(())
}

pub(super) fn insert_behaviour_packs(
    w: &mut PacketWrapper,
    _: &mut crate::ConnState,
) -> Result<()> {
    w.passthrough::<Bool>()?;
    w.writer().write_count(0);
    Ok(())
}

pub(super) fn telemetry_widen_type(
    w: &mut PacketWrapper,
    _: &mut crate::connection::ConnState,
) -> Result<()> {
    w.passthrough::<VarInt64>()?;
    w.map::<SByte, VarInt32FromI8>()?;
    Ok(())
}

pub(super) fn telemetry_narrow_type(
    w: &mut PacketWrapper,
    _: &mut crate::connection::ConnState,
) -> Result<()> {
    w.passthrough::<VarInt64>()?;
    w.map::<VarInt32FromI8, SByte>()?;
    Ok(())
}

struct VarInt32FromI8;
impl Codec for VarInt32FromI8 {
    type Value = i8;
    fn read(r: &mut Reader<'_>) -> Result<i8> {
        Ok(r.read_varint()? as i8)
    }
    fn write(w: &mut Writer, v: &i8) {
        w.write_varint(*v as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{downgrade, ids, upgrade};
    use super::*;
    use crate::connection::ConnState;
    use crate::direction::Direction;

    fn run(handler: fn(&mut PacketWrapper, &mut ConnState) -> Result<()>, input: &[u8]) -> Vec<u8> {
        let mut state = ConnState::new(860);
        let mut w = PacketWrapper::new(input);
        handler(&mut w, &mut state).expect("handler failed");
        w.finish()
    }

    #[test]
    fn mob_effect_add_then_drop_is_the_identity() {
        let original = [0x01u8, 0x02, 0x04, 0x06, 0x01, 0x08, 0x0A];
        let widened = run(mob_effect_add_ambient, &original);
        assert_eq!(widened.len(), original.len() + 1);
        assert_eq!(*widened.last().unwrap(), 0);
        assert_eq!(run(mob_effect_drop_ambient, &widened), original.to_vec());
    }

    #[test]
    fn interact_only_touches_open_inventory() {
        let original = [6u8, 0x2A];
        let widened = run(interact_add_position, &original);
        assert_eq!(widened.len(), original.len() + 12);
        assert_eq!(run(interact_drop_position, &widened), original.to_vec());

        let mut with_pos = vec![4u8, 0x2A];
        with_pos.extend_from_slice(&[0u8; 12]);
        assert_eq!(run(interact_add_position, &with_pos), with_pos);
        assert_eq!(run(interact_drop_position, &with_pos), with_pos);

        let plain = [0u8, 0x2A];
        assert_eq!(run(interact_add_position, &plain), plain.to_vec());
    }

    #[test]
    fn animate_gains_and_loses_the_float() {
        let original = [0x02u8, 0x05];
        let widened = run(animate_add_data, &original);
        assert_eq!(widened.len(), original.len() + 4);
        assert_eq!(run(animate_drop_data, &widened), original.to_vec());
    }

    #[test]
    fn telemetry_type_width_round_trips_including_negatives() {
        for raw in [0i8, 1, -1, 127, -128] {
            let original = [0x00u8, raw as u8];
            let widened = run(telemetry_widen_type, &original);
            assert_eq!(run(telemetry_narrow_type, &widened), original.to_vec());
        }
    }

    #[test]
    fn stack_preserves_texture_packs_version_experiments_and_editor_flags() {
        let modern = [
            1, 1, 1, b't', 1, b'v', 0, 1, b'*', 1, 0, 0, 0, 1, b'e', 1, 1, 0,
        ];
        let legacy = run(insert_behaviour_packs, &modern);
        assert_eq!(&legacy[..3], &[1, 0, 1]);
        assert_eq!(run(remove_behaviour_packs, &legacy), modern);
        let mut nonempty = vec![1, 1, 1, b'b', 1, b'v', 1, b's'];
        nonempty.extend_from_slice(&modern[1..]);
        assert_eq!(run(remove_behaviour_packs, &nonempty), modern);
    }

    #[test]
    fn both_directions_register_the_same_packets() {
        let down = downgrade();
        let up = upgrade();
        for id in [
            ids::MOB_EFFECT,
            ids::ANIMATE,
            ids::LEVEL_SOUND_EVENT,
            ids::ACTOR_EVENT,
        ] {
            assert!(down.touches(Direction::Clientbound, id));
            assert!(up.touches(Direction::Clientbound, id));
        }
    }
}
