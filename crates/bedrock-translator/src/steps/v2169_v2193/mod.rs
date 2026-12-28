mod camera;
mod dimension;
mod movement;
mod sub_chunk;
mod world;
use crate::{convert::response_2193, item_remap::Hop, packet_ids::ids, Direction, Translator};

fn build(name: &'static str, from: u32, to: u32) -> Translator {
    let hop = Hop {
        from,
        to,
        direction: Direction::Clientbound,
    };
    let step = Translator::new(name, from, to)
        .clientbound(ids::MOVE_DELTA_ACTOR, move |w, _| {
            movement::delta(w, to == 2193)
        })
        .clientbound(ids::CAMERA_PRESETS, move |w, _| {
            camera::presets(w, to == 2193)
        })
        .clientbound(ids::SUB_CHUNK, move |w, _| {
            sub_chunk::convert(w, to == 2193)
        })
        .clientbound(ids::DIMENSION_DATA, move |w, _| {
            dimension::convert(w, to == 2193)
        })
        .clientbound(ids::BIOME_DEFINITION_LIST, move |w, state| {
            world::biome_definition_list(w, state, to == 2193)
        })
        .clientbound(ids::BOSS_EVENT, move |w, _| {
            world::boss_event(w, to == 2193)
        })
        .serverbound(ids::BOSS_EVENT, move |w, _| {
            world::boss_event(w, from == 2193)
        })
        .clientbound(ids::PLAY_SOUND, move |w, _| {
            world::play_sound(w, to == 2193)
        })
        .clientbound(ids::ITEM_STACK_RESPONSE, move |w, _| response_2193(w, hop));
    if to == 2169 {
        step.cancel(Direction::Clientbound, ids::SET_PLAYER_FURNACE_OPTIONS)
    } else {
        step.cancel(Direction::Serverbound, ids::SET_PLAYER_FURNACE_OPTIONS)
    }
}

pub fn downgrade() -> Translator {
    build("v2193->v2169", 2169, 2193)
}
pub fn upgrade() -> Translator {
    build("v2169->v2193", 2193, 2169)
}
