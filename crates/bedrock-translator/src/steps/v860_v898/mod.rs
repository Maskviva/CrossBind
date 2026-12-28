mod commands;
mod gameplay;
use crate::convert::{
    aim::{
        presets,
        Layout::{BlockTags, Legacy},
    },
    text::{
        text,
        Format::{Named, Plain},
    },
};
use crate::mapping::IdShift;
use crate::packet_ids::ids;
use crate::rewriter::{ActorEventRewriter, SoundRewriter};
use crate::translator::Translator;
use gameplay::*;

const SOUND: IdShift = IdShift::inserted(12, 566);
const ACTOR_EVENT: IdShift = IdShift::inserted(1, 80);
const HEARTBEAT_KEY: u32 = 126;

pub fn downgrade() -> Translator {
    let step = Translator::new("v898->v860", 860, 898)
        .clientbound(ids::TEXT, |w, _| text(w, Plain, Named))
        .serverbound(ids::TEXT, |w, _| text(w, Named, Plain))
        .clientbound(ids::CAMERA_AIM_ASSIST_PRESETS, |w, _| {
            presets(w, Legacy, BlockTags)
        })
        .clientbound(ids::AVAILABLE_COMMANDS, |w, _| commands::available(w, true))
        .clientbound(ids::START_GAME, |w, _| {
            crate::convert::level::tick_death(w, true)
        })
        .clientbound(ids::MOB_EFFECT, mob_effect_add_ambient)
        .clientbound(ids::ANIMATE, animate_add_data)
        .clientbound(ids::RESOURCE_PACK_STACK, remove_behaviour_packs)
        .clientbound(ids::LEGACY_TELEMETRY_EVENT, telemetry_widen_type)
        .serverbound(ids::MOB_EFFECT, mob_effect_drop_ambient)
        .serverbound(ids::ANIMATE, animate_drop_data)
        .serverbound(ids::INTERACT, interact_drop_position);

    let step = SoundRewriter::new(SOUND, true, HEARTBEAT_KEY).register(step);
    ActorEventRewriter::new(ACTOR_EVENT, true).register(step)
}

pub fn upgrade() -> Translator {
    let step = Translator::new("v860->v898", 898, 860)
        .clientbound(ids::TEXT, |w, _| text(w, Named, Plain))
        .serverbound(ids::TEXT, |w, _| text(w, Plain, Named))
        .clientbound(ids::CAMERA_AIM_ASSIST_PRESETS, |w, _| {
            presets(w, BlockTags, Legacy)
        })
        .clientbound(ids::AVAILABLE_COMMANDS, |w, _| {
            commands::available(w, false)
        })
        .clientbound(ids::START_GAME, |w, _| {
            crate::convert::level::tick_death(w, false)
        })
        .clientbound(ids::MOB_EFFECT, mob_effect_drop_ambient)
        .clientbound(ids::ANIMATE, animate_drop_data)
        .clientbound(ids::RESOURCE_PACK_STACK, insert_behaviour_packs)
        .clientbound(ids::LEGACY_TELEMETRY_EVENT, telemetry_narrow_type)
        .serverbound(ids::MOB_EFFECT, mob_effect_add_ambient)
        .serverbound(ids::ANIMATE, animate_add_data)
        .serverbound(ids::INTERACT, interact_add_position);

    let step = SoundRewriter::new(SOUND, false, HEARTBEAT_KEY).register(step);
    ActorEventRewriter::new(ACTOR_EVENT, false).register(step)
}
