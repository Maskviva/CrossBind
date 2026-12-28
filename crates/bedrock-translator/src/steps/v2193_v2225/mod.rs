mod skin;
mod world;
use crate::{packet_ids::ids, Direction, Translator};

fn build(name: &'static str, from: u32, to: u32) -> Translator {
    let step = Translator::new(name, from, to)
        .clientbound(ids::ANIMATE, move |w, _| world::animate(w, to == 2225))
        .serverbound(ids::ANIMATE, move |w, _| world::animate(w, from == 2225))
        .clientbound(ids::PLAYER_LIST, move |w, _| skin::players(w, to == 2225))
        .clientbound(ids::PLAYER_SKIN, move |w, _| {
            skin::standalone(w, to == 2225)
        })
        .serverbound(ids::PLAYER_SKIN, move |w, _| {
            skin::standalone(w, from == 2225)
        })
        .clientbound(ids::START_GAME, move |w, _| world::migration(w, to == 2225))
        .clientbound(ids::DIMENSION_DATA, move |w, _| {
            world::dimension_data(w, to == 2225)
        })
        .clientbound(ids::FULL_CHUNK_DATA, move |w, _| {
            world::biome_flag(w, to == 2225)
        });
    if to == 2193 {
        step.cancel(Direction::Clientbound, ids::CLIENTBOUND_MATCHMAKING_STATE)
    } else {
        step.cancel(Direction::Serverbound, ids::CLIENTBOUND_MATCHMAKING_STATE)
    }
}

pub fn downgrade() -> Translator {
    build("v2225->v2193", 2193, 2225)
}
pub fn upgrade() -> Translator {
    build("v2193->v2225", 2225, 2193)
}
