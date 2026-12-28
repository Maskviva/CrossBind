use crate::PacketWrapper;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::OnceLock;

use crate::connection::ConnState;
use crate::direction::Direction;
use crate::manager::Registry;
use crate::packet_ids;
use crate::steps::v1001_v2168::{play_sound_loop_label, sub_chunk_mode_label};
use crate::translator::Translator;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Unchanged,
    Rewritten(Vec<u8>),
    Drop,
}

pub struct Translation {
    pub outcome: Outcome,
    pub filtered: bool,
    pub notices: Vec<String>,
}

impl Translation {
    fn plain(outcome: Outcome) -> Translation {
        Translation {
            outcome,
            filtered: false,
            notices: Vec::new(),
        }
    }
}

pub fn trace_limit() -> u32 {
    static LIMIT: OnceLock<u32> = OnceLock::new();
    *LIMIT.get_or_init(|| {
        let on = std::env::var("CROSSBIND_TRACE")
            .map(|v| {
                let v = v.trim().to_ascii_lowercase();
                v == "1" || v == "true" || v == "on" || v == "yes"
            })
            .unwrap_or(false);
        if !on {
            return 0;
        }
        std::env::var("CROSSBIND_TRACE_LIMIT")
            .ok()
            .and_then(|v| v.trim().parse::<u32>().ok())
            .filter(|v| *v > 0)
            .unwrap_or(200_000)
    })
}

static TRACE_SEQ: AtomicU32 = AtomicU32::new(0);

pub fn translate(
    registry: &Registry,
    state: &mut ConnState,
    direction: Direction,
    packet_id: u16,
    body: &[u8],
) -> Translation {
    let mut result = translate_inner(registry, state, direction, packet_id, body);

    let limit = trace_limit();
    if limit != 0 {
        let seq = TRACE_SEQ.fetch_add(1, Ordering::Relaxed);
        if seq == 0 {
            result.notices.push(format!(
                "packet trace on (CROSSBIND_TRACE=1), cap {limit} lines; unset it or set CROSSBIND_TRACE=0 to turn off"
            ));
            result.notices.push(format!(
                "SubChunk mode {} (override with CROSSBIND_SUBCHUNK)",
                sub_chunk_mode_label()
            ));
            result.notices.push(format!(
                "PlaySound LoopCount {} (override with CROSSBIND_PLAYSOUND_LOOPS)",
                play_sound_loop_label()
            ));
            result.notices.push(format!(
                "blob cache {} (override with CROSSBIND_BLOB_CACHE)",
                if crate::steps::v975_v1001::blob_cache_enabled() {
                    "on"
                } else {
                    "off — sub-chunks sent inline"
                }
            ));
        }
        if seq < limit {
            let what = match &result.outcome {
                Outcome::Unchanged => format!("forward {} B", body.len()),
                Outcome::Rewritten(bytes) => {
                    format!("rewrite {} B -> {} B", body.len(), bytes.len())
                }
                Outcome::Drop if result.filtered => "filtered".to_owned(),
                Outcome::Drop => "DROP".to_owned(),
            };
            result.notices.push(format!(
                "trace {seq} {} id={packet_id} {} [{what}]",
                direction.as_str(),
                packet_ids::label(packet_id),
            ));
            if packet_id == packet_ids::ids::DISCONNECT {
                if let Some(reason) = crate::diag::disconnect_reason(body) {
                    result.notices.push(format!(
                        "trace {} Disconnect reason={reason}",
                        direction.as_str()
                    ));
                }
            }
        }
    }

    result
}

fn translate_inner(
    registry: &Registry,
    state: &mut ConnState,
    direction: Direction,
    packet_id: u16,
    body: &[u8],
) -> Translation {
    if direction == Direction::Serverbound
        && matches!(
            packet_id,
            packet_ids::ids::REQUEST_NETWORK_SETTINGS | packet_ids::ids::LOGIN
        )
    {
        if let Some(prefix) = body.get(..4) {
            let protocol = u32::from_be_bytes(prefix.try_into().unwrap());
            if state.is_identified() && state.client_protocol != protocol {
                return Translation::plain(Outcome::Drop);
            }
            if registry.chain(protocol).is_none() {
                state.identify(protocol);
                let mut result = Translation::plain(Outcome::Unchanged);
                if !state.warned_unsupported {
                    state.warned_unsupported = true;
                    result.notices.push(format!(
                        "no active route for {}; preserving the native handshake",
                        state.describe_client()
                    ));
                }
                return result;
            }
            if protocol == state.server_protocol {
                state.identify(protocol);
                return Translation::plain(Outcome::Unchanged);
            }
        }
    }
    let mut current: Option<Vec<u8>> = None;
    let mut notices: Vec<String> = Vec::new();

    match run_steps(
        registry.base(),
        state,
        direction,
        packet_id,
        body,
        &mut current,
        &mut notices,
        false,
    ) {
        StepFlow::Continue => {}
        flow @ (StepFlow::Drop | StepFlow::Filtered) => {
            notices.append(&mut state.notices);
            return Translation {
                outcome: Outcome::Drop,
                filtered: matches!(flow, StepFlow::Filtered),
                notices,
            };
        }
        StepFlow::Failed => {
            notices.append(&mut state.notices);
            return Translation {
                outcome: Outcome::Unchanged,
                filtered: false,
                notices,
            };
        }
    }

    if state.is_identified() && !state.is_native() {
        match registry.chain(state.client_protocol) {
            Some(chain) => {
                let steps = match direction {
                    Direction::Serverbound => &chain.serverbound,
                    Direction::Clientbound => &chain.clientbound,
                };
                let previous = (steps.len() > 1
                    && direction == Direction::Clientbound
                    && packet_id == packet_ids::ids::ITEM_REGISTRY)
                    .then(|| {
                        let mut old = Box::new(ConnState::new(state.server_protocol));
                        state.swap_item_state(&mut old);
                        old
                    });
                match run_steps(
                    steps,
                    state,
                    direction,
                    packet_id,
                    body,
                    &mut current,
                    &mut notices,
                    true,
                ) {
                    StepFlow::Continue => {}
                    flow @ (StepFlow::Drop | StepFlow::Filtered | StepFlow::Failed) => {
                        if let Some(mut old) = previous {
                            state.swap_item_state(&mut old);
                        }
                        notices.append(&mut state.notices);
                        return Translation {
                            outcome: Outcome::Drop,
                            filtered: matches!(flow, StepFlow::Filtered),
                            notices,
                        };
                    }
                }
            }
            None => {
                if !state.warned_unsupported {
                    state.warned_unsupported = true;
                    notices.push(format!(
                        "no translation path from {} to {}; forwarding untranslated",
                        crate::versions::describe(state.client_protocol),
                        crate::versions::describe(state.server_protocol),
                    ));
                }
            }
        }
    }

    if !state.notices.is_empty() {
        notices.append(&mut state.notices);
    }

    let outcome = match current {
        Some(bytes) if bytes.as_slice() != body => Outcome::Rewritten(bytes),
        _ => Outcome::Unchanged,
    };
    if direction == Direction::Serverbound && crate::diag::enabled() {
        let rewritten = match &outcome {
            Outcome::Rewritten(bytes) => Some(bytes.clone()),
            _ => None,
        };
        state.last_serverbound = Some((packet_id, body.to_vec(), rewritten));
    }
    if notices.is_empty() {
        Translation::plain(outcome)
    } else {
        Translation {
            outcome,
            filtered: false,
            notices,
        }
    }
}

enum StepFlow {
    Continue,
    Filtered,
    Drop,
    Failed,
}

#[allow(clippy::too_many_arguments)]
fn run_steps(
    steps: &[std::sync::Arc<Translator>],
    state: &mut ConnState,
    direction: Direction,
    packet_id: u16,
    original: &[u8],
    current: &mut Option<Vec<u8>>,
    notices: &mut Vec<String>,
    drop_on_failure: bool,
) -> StepFlow {
    for step in steps {
        if step.is_cancelled(direction, packet_id) {
            return StepFlow::Filtered;
        }
        let Some(handler) = step.handler(direction, packet_id) else {
            continue;
        };

        let produced = {
            let input: &[u8] = current.as_deref().unwrap_or(original);
            let mut wrapper = PacketWrapper::new(input);
            match handler(&mut wrapper, state) {
                Ok(()) => {
                    if wrapper.is_cancelled() {
                        return StepFlow::Drop;
                    }
                    wrapper.finish()
                }
                Err(err) => {
                    if state.first_failure(direction, packet_id) {
                        let outcome = if drop_on_failure {
                            "dropping it — an untranslated body handed to a peer on \
                             the other version is how this turns into a crash rather \
                             than a gap"
                        } else {
                            "forwarding it untranslated"
                        };
                        notices.push(format!(
                            "{}: failed to translate {} {}: {err} — {outcome}. \
                             Further failures on this packet stay silent for this \
                             connection.",
                            step.name,
                            direction.as_str(),
                            packet_ids::label(packet_id),
                        ));
                    }
                    return StepFlow::Failed;
                }
            }
        };
        *current = Some(produced);
    }
    StepFlow::Continue
}
