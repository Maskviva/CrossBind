# `bedrock-protocol/src/rewriter/mod.rs`

## Overview

Reusable rewriters: the remapping that repeats across every version step.

Sound-event and actor-event ids shift at almost every version boundary, and
the same handful of packets carry them each time. Writing those handlers
once and parameterising by the shift keeps five version steps from
containing five copies of the same `AddPlayer` field walk — which is exactly
the code that would rot the moment one of them gained a field.
