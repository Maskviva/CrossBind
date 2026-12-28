# `bedrock-protocol/src/steps/mod.rs`

## Overview

Version-to-version translation steps.

One module per adjacent version pair, each exposing `downgrade()` and
`upgrade()`:

* `downgrade()` — server on the **older** version, client on the newer one.
* `upgrade()` — server on the **newer** version, client on the older one.

Both are needed for a pair to be fully traversable, and [`all`] returns every
one of them so the registry can chain any two supported versions.

### Coverage

Steps exist for 859 <-> 860 <-> 898 <-> 924 <-> 944 <-> 975 <-> 1001 <-> 2168.
Non-adjacent
pairs are handled by chaining, so a v859 client can reach a v975 server
through five hops without a dedicated step.

Extending downward (844 and older) needs the wire-format differences for
those boundaries; see `docs/ADDING-A-VERSION.md`.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
/// Every step, in both directions.
pub fn all() -> Vec<Arc<Translator>> {
    vec![
        Arc::new(v859_v860::downgrade()),
        Arc::new(v859_v860::upgrade()),
        Arc::new(v860_v898::downgrade()),
        Arc::new(v860_v898::upgrade()),
        Arc::new(v898_v924::downgrade()),
        Arc::new(v898_v924::upgrade()),
        Arc::new(v924_v944::downgrade()),
        Arc::new(v924_v944::upgrade()),
        Arc::new(v944_v975::downgrade()),
        Arc::new(v944_v975::upgrade()),
        Arc::new(v975_v1001::downgrade()),
        Arc::new(v975_v1001::upgrade()),
        Arc::new(v1001_v2168::downgrade()),
        Arc::new(v1001_v2168::upgrade()),
    ]
}
```
