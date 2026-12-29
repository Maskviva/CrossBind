mod network;
mod start_game;
mod world;
use crate::convert::text::{
    text,
    Format::{Categorized, Queued},
};
use crate::{packet_ids::ids, Translator};

pub fn downgrade() -> Translator {
    Translator::new("v2259->v2225", 2225, 2259)
        .clientbound(ids::TEXT, |w, _| text(w, Categorized, Queued))
        .serverbound(ids::TEXT, |w, _| text(w, Queued, Categorized))
        .clientbound(ids::NETWORK_SETTINGS, |w, _| network::settings(w, true))
        .clientbound(ids::START_GAME, |w, _| start_game::managed_chat(w, true))
        .clientbound(ids::PLAY_SOUND, |w, _| world::play_sound(w, true))
        .clientbound(ids::TRANSFER, |w, _| world::transfer(w, true))
        .serverbound(ids::COMMAND_REQUEST, |w, _| {
            world::command_request(w, false)
        })
        .serverbound(ids::COMMAND_BLOCK_UPDATE, |w, _| {
            world::command_block_update(w, false)
        })
        .clientbound(ids::COMMAND_OUTPUT, |w, _| world::command_output(w, true))
        .clientbound(ids::STRUCTURE_BLOCK_UPDATE, |w, _| {
            world::structure_block_update(w, true)
        })
        .serverbound(ids::STRUCTURE_BLOCK_UPDATE, |w, _| {
            world::structure_block_update(w, false)
        })
}

pub fn upgrade() -> Translator {
    Translator::new("v2225->v2259", 2259, 2225)
        .clientbound(ids::TEXT, |w, _| text(w, Queued, Categorized))
        .serverbound(ids::TEXT, |w, _| text(w, Categorized, Queued))
        .clientbound(ids::NETWORK_SETTINGS, |w, _| network::settings(w, false))
        .clientbound(ids::START_GAME, |w, _| start_game::managed_chat(w, false))
        .clientbound(ids::PLAY_SOUND, |w, _| world::play_sound(w, false))
        .clientbound(ids::TRANSFER, |w, _| world::transfer(w, false))
        .serverbound(ids::COMMAND_REQUEST, |w, _| {
            world::command_request(w, true)
        })
        .serverbound(ids::COMMAND_BLOCK_UPDATE, |w, _| {
            world::command_block_update(w, true)
        })
        .clientbound(ids::COMMAND_OUTPUT, |w, _| world::command_output(w, false))
        .clientbound(ids::STRUCTURE_BLOCK_UPDATE, |w, _| {
            world::structure_block_update(w, false)
        })
        .serverbound(ids::STRUCTURE_BLOCK_UPDATE, |w, _| {
            world::structure_block_update(w, true)
        })
}
