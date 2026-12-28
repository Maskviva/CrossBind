# `bedrock-protocol/src/pipeline.rs`

## Overview

Runs one packet through a chain of translation steps.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
/// What should happen to the packet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// No step touched it, or a base step failed; forward the original bytes.
    Unchanged,
    /// Forward this body instead.
    Rewritten(Vec<u8>),
    /// Swallow it.
    Drop,
}
```

```rust
/// Result of translating one packet.
pub struct Translation {
    pub outcome: Outcome,
    /// Messages the caller should log. Empty on the overwhelming majority of
    /// packets, and `Vec::new()` does not allocate, so this costs nothing on
    /// the hot path.
    pub notices: Vec<String>,
}
```

```rust
// ── Diagnostic packet trace ─────────────────────────────────────────────
//
// A translation that *fails* logs itself: `run_steps` pushes a notice naming the
// step and the packet. The failure that mechanism cannot see is the opposite
// one — every handler returns `Ok`, the bytes are still wrong for the far side,
// and the peer closes the connection with nothing written to the log at all. The
// symptom is a player who connects and disappears a second later, and the only
// thing that narrows it down is knowing which packet was in flight last.
//
// So: a trace of every packet crossing the pipeline. It rides the existing
// `notices` channel, so the loader logs it with no changes there.
```

```rust
/// How many trace lines to emit before going quiet. `0` disables tracing.
///
/// **Opt-in, off by default.** `CROSSBIND_TRACE=1` (or `true`/`on`/`yes`) turns
/// it on; anything else, including unset, leaves it off. A verbose per-packet
/// trace is the right tool while chasing the "connects, then silently drops a
/// second later" failure mode documented above — but it is not something a
/// server should be paying to log by default. An earlier revision had this
/// backwards (on by default, `=0` to silence it), on the reasoning that a
/// diagnostic nobody remembered to enable is as good as no diagnostic. That
/// traded a discoverability problem for a much worse one: every server running
/// the mod paid the logging cost whether or not anyone was debugging anything.
/// The actual discoverability fix is a correct usage example (see the README),
/// not an inverted default — including the caveat that `CROSSBIND_TRACE=1
/// ./bedrock_server` sets the variable in a POSIX shell, not in Windows
/// `cmd.exe` or PowerShell, which need `set CROSSBIND_TRACE=1 && ...` or
/// `$env:CROSSBIND_TRACE=1` respectively.
///
/// The cap exists so an unbounded trace cannot bury the tail, which is the part
/// that matters. It defaults high enough to cover a whole spawn sequence,
/// because a cap that truncates before the disconnect hides exactly the lines
/// the trace was added to capture. `CROSSBIND_TRACE_LIMIT` overrides it.
fn trace_limit() -> u32 {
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
```

```rust
/// Sequence number for trace lines. Process-wide, so lines from two connections
/// interleave in one ordered stream rather than two ambiguous ones.
static TRACE_SEQ: AtomicU32 = AtomicU32::new(0);
```

```rust
/// Translate one packet.
///
/// Ordering matters and is not obvious: the base steps run **before** the chain
/// is looked up, because the base step for `RequestNetworkSettings` is what
/// discovers the client's protocol in the first place. Resolving the chain any
/// earlier would resolve it against a client protocol of 0.
///
/// # Failure policy
///
/// A step that returns an error never yields half-translated output — that is
/// the one outcome guaranteed to be wrong. What happens instead depends on
/// which phase failed, and the asymmetry is deliberate:
///
/// * **Chain step** — [`Outcome::Drop`]. The packet is thrown away. The
///   original bytes were forwarded here for one release, on the reading that
///   "wrong for the other side's version" is recoverable and loud. It is
///   neither. Handing a v975 body to a v2168 client is not a gap in the
///   stream, it is a body the peer will parse under the wrong layout —
///   counts read as lengths, lengths read as counts — and that is the
///   difference between a missing sub-chunk and a client that dies on the
///   spot. A handler is only registered for a packet whose bytes *differ*
///   across the boundary, so forwarding it raw is wrong by construction.
///   Forwarding also discarded any earlier hop's work in a multi-step chain,
///   which made a two-hop failure worse than a one-hop failure.
/// * **Base step** — [`Outcome::Unchanged`], as before. Dropping the login
///   handshake would replace a client's "version mismatch" screen with a
///   connection that simply hangs. Degrading to the vanilla refusal is the
///   whole point of the base step.
///
/// Either way the failure is reported once per direction and packet id per
/// connection (see [`ConnState::first_failure`]). Reporting every occurrence
/// buried the first one: a failing chunk packet repeats hundreds of times a
/// second, and the interesting fact is *which* packet, not how many.
/// First `n` bytes as spaced hex, for trace lines that have to show wire shape
/// rather than just a length. A length tells you a handler ran; only the bytes
/// tell you it ran on the layout it thought it was looking at.
fn hex_head(bytes: &[u8], n: usize) -> String {
    bytes
        .iter()
        .take(n)
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}
```

```rust
    let limit = trace_limit();
    if limit != 0 {
        let seq = TRACE_SEQ.fetch_add(1, Ordering::Relaxed);
        // One banner, on the very first packet the process ever translates.
        // Its job is to make "the trace is running" and "this is the new build"
        // visible in the log, so a run that produces no trace lines can only
        // mean the build is stale — not that a flag was set wrong.
        if seq == 0 {
            result.notices.push(format!(
                "packet trace on (CROSSBIND_TRACE=1), cap {limit} lines; unset it or set CROSSBIND_TRACE=0 to turn off"
            ));
            // Which SubChunk shape is live. A capture that does not say this
            // cannot be told apart from a capture taken under a different one,
            // and three in a row were misread that way.
            result.notices.push(format!(
                "SubChunk mode {} (override with CROSSBIND_SUBCHUNK)",
                crate::steps::v1001_v2168::sub_chunk_mode_label()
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
                Outcome::Rewritten(bytes) => match packet_id {
                    58 => format!(
                        "rewrite {} B -> {} B head={}",
                        body.len(),
                        bytes.len(),
                        hex_head(bytes, 16)
                    ),
                    // SubChunk. Both sides, unlike 58: the open question is
                    // whether the *input* parses the way the handler assumes,
                    // and an output head cannot answer that — a handler working
                    // from a wrong model still emits a self-consistent packet.
                    // 32 bytes covers the header plus the whole first entry.
                    174 => format!(
                        "rewrite {} B -> {} B in={} out={}",
                        body.len(),
                        bytes.len(),
                        hex_head(body, 32),
                        hex_head(bytes, 32)
                    ),
                    // ClientCacheBlobStatus. Only useful with the blob cache
                    // switched back on, and then it is the whole question: the
                    // first bytes are the miss count and the hit count, and
                    // which of the two is non-zero decides whether the server
                    // owes the client any blob data at all.
                    135 => format!(
                        "rewrite {} B -> {} B in={} out={}",
                        body.len(),
                        bytes.len(),
                        hex_head(body, 12),
                        hex_head(bytes, 12)
                    ),
                    _ => format!("rewrite {} B -> {} B", body.len(), bytes.len()),
                },
                Outcome::Drop => "DROP".to_owned(),
            };
            result.notices.push(format!(
                "trace {seq} {} id={packet_id} {} [{what}]",
                direction.as_str(),
                packet_ids::label(packet_id),
            ));
        }
```

```rust
        // Disconnect always gets a line, budget or not. It arrives *after* the
        // spawn burst that would have spent the budget, and it answers the one
        // question the rest of the trace cannot: whether the server kicked the
        // player (a Disconnect appears) or the client left on its own (none
        // does). Those two point at opposite halves of the pipeline.
        if packet_id == packet_ids::ids::DISCONNECT {
            // Disconnect body is `bool hide_screen` then a uvarint-prefixed
            // `String message`. Parse it properly so the reason is legible
            // instead of a length-prefix-mangled byte soup.
            let parsed = (|| -> bedrock_codec::Result<(bool, String)> {
                let mut r = Reader::new(body);
                let hide = Bool::read(&mut r)?;
                let msg = Str::read(&mut r)?;
                Ok((hide, msg))
            })();
            let line = match parsed {
                Ok((hide, msg)) => format!(
                    "trace {} Disconnect ({} B, hide_screen={}): {msg}",
                    direction.as_str(),
                    body.len(),
                    hide,
                ),
                Err(_) => {
                    let raw: String = body
                        .iter()
                        .take(240)
                        .map(|b| {
                            if b.is_ascii_graphic() || *b == b' ' {
                                *b as char
                            } else {
                                '.'
                            }
                        })
                        .collect();
                    format!(
                        "trace {} Disconnect body ({} B, unparseable): {raw}",
                        direction.as_str(),
                        body.len(),
                    )
                }
            };
            result.notices.push(line);
        }
    }
```

```rust
    // Phase 1 — always-on steps (login interception, diagnostics).
    match run_steps(
        registry.base(),
        state,
        direction,
        packet_id,
        body,
        &mut current,
        &mut notices,
    ) {
        StepFlow::Continue => {}
        StepFlow::Drop => {
            return Translation {
                outcome: Outcome::Drop,
                notices,
            }
        }
        // Phase 1 (base) keeps the old policy: see the failure policy above.
        StepFlow::Failed => {
            notices.append(&mut state.notices);
            return Translation {
                outcome: Outcome::Unchanged,
                notices,
            };
        }
    }
```

```rust
    // Phase 2 — the version chain, now that the client protocol is known.
    if state.is_identified() && !state.is_native() {
        match registry.chain(state.client_protocol) {
            Some(chain) => {
                let steps = match direction {
                    Direction::Serverbound => &chain.serverbound,
                    Direction::Clientbound => &chain.clientbound,
                };
                match run_steps(
                    steps,
                    state,
                    direction,
                    packet_id,
                    body,
                    &mut current,
                    &mut notices,
                    true, // chain failures drop; see the failure policy above
                ) {
                    StepFlow::Continue => {}
                    // Failure and cancellation land in the same place on a
                    // chain step: nothing this side produced is safe to hand
                    // to a peer on the other version.
                    StepFlow::Drop | StepFlow::Failed => {
                        notices.append(&mut state.notices);
                        return Translation {
                            outcome: Outcome::Drop,
                            notices,
                        };
                    }
                }
            }
            None => {
                // No route to this client's version. Say so once, then behave
                // as a plain passthrough — the connection is almost certainly
                // doomed, but spamming a line per packet helps nobody.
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
```

```rust
    // Drain anything handlers wanted logged.
    if !state.notices.is_empty() {
        notices.append(&mut state.notices);
    }
```

```rust
        // Scoped so the borrow of `current` ends before we assign to it.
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
                    // Once per direction and packet id, per connection.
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
```
