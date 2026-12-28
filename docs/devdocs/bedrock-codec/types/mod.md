# `bedrock-codec/src/types/mod.rs`

## Overview

Field types, grouped by what they describe.

Everything is re-exported flat so a handler needs one `use`. Version-specific
shapes keep their version in the name (`ItemInstanceV975`,
`LevelSettingsV944`) — that suffix is load-bearing, not decoration.
