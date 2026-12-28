use crate::item_remap::Hop;
use crate::packet_ids::ids::*;
use crate::{convert, Direction, Translator};

pub(crate) fn register_shared(mut step: Translator) -> Translator {
    let server = step.server_protocol;
    let client = step.client_protocol;
    for direction in [Direction::Clientbound, Direction::Serverbound] {
        let (from, to) = if direction == Direction::Clientbound {
            (server, client)
        } else {
            (client, server)
        };
        let hop = Hop {
            from,
            to,
            direction,
        };
        for id in [
            INVENTORY_CONTENT,
            INVENTORY_SLOT,
            PLAYER_EQUIPMENT,
            MOB_ARMOR_EQUIPMENT,
            ADD_ITEM_ACTOR,
            ADD_PLAYER,
            ADD_ACTOR,
            CREATIVE_CONTENT,
        ] {
            if direction == Direction::Serverbound && !matches!(id, PLAYER_EQUIPMENT | ADD_ACTOR) {
                continue;
            }
            step = step.before(direction, id, move |w, s| {
                convert::shared::rewrite(w, s, hop, id)
            });
        }
        step = step.register(direction, INVENTORY_TRANSACTION, move |w, s| {
            convert::transaction::transaction(w, s, hop)
        });
        if direction == Direction::Clientbound {
            step = step.clientbound(AVAILABLE_ACTOR_ID_LIST, move |w, s| {
                convert::shared::actor_registry(w, s, hop)
            });
            step = step.clientbound(UPDATE_BLOCK, move |w, _| {
                convert::level::update_block(w, hop)
            });
            step = step.clientbound(CRAFTING_DATA, move |w, s| convert::recipes(w, s, hop));
            step = step.clientbound(ITEM_REGISTRY, move |w, s| convert::registry(w, s, hop));
        } else {
            step = step.serverbound(PLAYER_AUTH_INPUT, move |w, s| {
                convert::input::auth_input(w, s, hop)
            });
            step = step.serverbound(ITEM_STACK_REQUEST, move |w, s| convert::requests(w, s, hop));
        }
    }
    step
}
