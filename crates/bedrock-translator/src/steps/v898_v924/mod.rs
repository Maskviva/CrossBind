use crate::convert::{
    aim::{
        presets,
        Layout::{BlockTags, Families},
    },
    text::{
        text,
        Format::{Categorized, Named},
    },
};
use crate::mapping::IdShift;
use crate::rewriter::SoundRewriter;
use crate::translator::Translator;
use crate::{packet_ids::ids, Direction};

const SOUND: IdShift = IdShift::inserted(19, 578);
const HEARTBEAT_KEY: u32 = 126;

const AIM_ASSIST_KEYS: &[u32] = &[136, 137, 138];

pub fn downgrade() -> Translator {
    let step = Translator::new("v924->v898", 898, 924)
        .clientbound(ids::TEXT, |w, _| text(w, Named, Categorized))
        .serverbound(ids::TEXT, |w, _| text(w, Categorized, Named))
        .clientbound(ids::CAMERA_AIM_ASSIST_PRESETS, |w, _| {
            presets(w, BlockTags, Families)
        })
        .clientbound(ids::START_GAME, |w, _| {
            crate::convert::level::relocate_ids(w, true)
        });
    SoundRewriter::new(SOUND, true, HEARTBEAT_KEY)
        .with_dropped_keys(AIM_ASSIST_KEYS)
        .register(step)
}

pub fn upgrade() -> Translator {
    let step = Translator::new("v898->v924", 924, 898)
        .cancel_all(
            Direction::Clientbound,
            &[ids::VOXEL_SHAPES, ids::CAMERA_SPLINE],
        )
        .clientbound(ids::TEXT, |w, _| text(w, Categorized, Named))
        .serverbound(ids::TEXT, |w, _| text(w, Named, Categorized))
        .clientbound(ids::CAMERA_AIM_ASSIST_PRESETS, |w, _| {
            presets(w, Families, BlockTags)
        })
        .clientbound(ids::START_GAME, |w, _| {
            crate::convert::level::relocate_ids(w, false)
        });
    SoundRewriter::new(SOUND, false, HEARTBEAT_KEY)
        .with_dropped_keys(AIM_ASSIST_KEYS)
        .register(step)
}
