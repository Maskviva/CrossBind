use std::sync::Arc;

use crate::translator::Translator;

mod shared;
pub mod v1001_v2168;
pub mod v2168_v2169;
pub mod v2169_v2193;
pub mod v2193_v2225;
pub mod v2225_v2259;
pub mod v859_v860;
pub mod v860_v898;
pub mod v898_v924;
pub mod v924_v944;
pub mod v944_v975;
pub mod v975_v1001;

pub fn all() -> Vec<Arc<Translator>> {
    let steps = vec![
        v859_v860::downgrade(),
        v859_v860::upgrade(),
        v860_v898::downgrade(),
        v860_v898::upgrade(),
        v898_v924::downgrade(),
        v898_v924::upgrade(),
        v924_v944::downgrade(),
        v924_v944::upgrade(),
        v944_v975::downgrade(),
        v944_v975::upgrade(),
        v975_v1001::downgrade(),
        v975_v1001::upgrade(),
        v1001_v2168::downgrade(),
        v1001_v2168::upgrade(),
        v2168_v2169::downgrade(),
        v2168_v2169::upgrade(),
        v2169_v2193::downgrade(),
        v2169_v2193::upgrade(),
        v2193_v2225::downgrade(),
        v2193_v2225::upgrade(),
        v2225_v2259::downgrade(),
        v2225_v2259::upgrade(),
    ];
    steps
        .into_iter()
        .map(|step| Arc::new(shared::register_shared(step)))
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::versions::TRANSLATABLE;

    #[test]
    fn every_adjacent_pair_has_both_directions() {
        let steps = super::all();
        for pair in TRANSLATABLE.windows(2) {
            let (older, newer) = (pair[0], pair[1]);
            assert!(
                steps
                    .iter()
                    .any(|s| s.server_protocol == older && s.client_protocol == newer),
                "missing downgrade step {older} <- {newer}"
            );
            assert!(
                steps
                    .iter()
                    .any(|s| s.server_protocol == newer && s.client_protocol == older),
                "missing upgrade step {newer} <- {older}"
            );
        }
    }

    #[test]
    fn no_step_claims_a_version_outside_the_translatable_set() {
        for step in super::all() {
            assert!(
                TRANSLATABLE.contains(&step.server_protocol),
                "{} names untranslatable server protocol {}",
                step.name,
                step.server_protocol
            );
            assert!(
                TRANSLATABLE.contains(&step.client_protocol),
                "{} names untranslatable client protocol {}",
                step.name,
                step.client_protocol
            );
        }
    }
}
