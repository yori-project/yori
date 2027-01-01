//! A surface has at most one owner of its background effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protocol {
    Common,
    Kde,
}

#[derive(Debug)]
pub enum Effect<C, K> {
    Common(C),
    Kde(K),
}

impl<C, K> Effect<C, K> {
    pub fn protocol(&self) -> Protocol {
        match self {
            Self::Common(_) => Protocol::Common,
            Self::Kde(_) => Protocol::Kde,
        }
    }
}

pub fn reconcile<C, K>(
    current: &mut Option<Effect<C, K>>,
    wanted: Option<Protocol>,
    release: impl FnOnce(Effect<C, K>),
    create: impl FnOnce(Protocol) -> Option<Effect<C, K>>,
) {
    if current.as_ref().map(Effect::protocol) == wanted {
        return;
    }
    if let Some(previous) = current.take() {
        release(previous);
    }
    *current = wanted.and_then(create);
}

pub fn preferred(common: bool, kde: bool) -> Option<Protocol> {
    if common { Some(Protocol::Common) } else { kde.then_some(Protocol::Kde) }
}

#[cfg(test)]
mod tests {
    use super::{preferred, reconcile, Effect, Protocol::*};

    #[test]
    fn a_surface_follows_removal_restoration_and_reset() {
        for kde in [false, true] {
            let mut effect = None;
            let mut released = Vec::new();
            for (supported, expected) in [
                (Some(true), Some(Common)),
                (Some(true), Some(Common)),
                (Some(false), kde.then_some(Kde)),
                (Some(true), Some(Common)),
                (None, None),
            ] {
                reconcile(
                    &mut effect,
                    supported.and_then(|common| preferred(common, kde)),
                    |old| released.push(old.protocol()),
                    |protocol| Some(match protocol {
                        Common => Effect::Common(()),
                        Kde => Effect::Kde(()),
                    }),
                );
                assert_eq!(effect.as_ref().map(Effect::protocol), expected);
            }
            let expected = if kde { vec![Common, Kde, Common] } else { vec![Common, Common] };
            assert_eq!(released, expected);
        }
    }
}
