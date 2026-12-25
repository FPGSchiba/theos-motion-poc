//! The pairs of parts that never touch each other.

use rapier3d::prelude::{ColliderHandle, PairFilterContext, PhysicsHooks, SolverFlags};

type Pair = (ColliderHandle, ColliderHandle);

/// The `no_contact` pairs of all dolls of one world, as a hook of Rapier: such a pair gets no
/// contacts. Rapier asks it only about colliders with `ActiveHooks::FILTER_CONTACT_PAIRS`.
#[derive(Debug, Clone, Default)]
pub struct PairFilter {
    /// Each pair in the order of [`sorted`], and the list in the order of [`key`].
    pairs: Vec<Pair>,
}

impl PairFilter {
    /// Adds pairs of colliders, in any order.
    pub(super) fn extend(&mut self, pairs: impl IntoIterator<Item = Pair>) {
        self.pairs
            .extend(pairs.into_iter().map(|(a, b)| sorted(a, b)));
        self.pairs.sort_unstable_by_key(key);
    }

    fn contains(&self, a: ColliderHandle, b: ColliderHandle) -> bool {
        let wanted = key(&sorted(a, b));
        self.pairs.binary_search_by_key(&wanted, key).is_ok()
    }
}

impl PhysicsHooks for PairFilter {
    fn filter_contact_pair(&self, context: &PairFilterContext<'_>) -> Option<SolverFlags> {
        (!self.contains(context.collider1, context.collider2)).then(SolverFlags::default)
    }
}

/// The pair with the lower handle first.
fn sorted(a: ColliderHandle, b: ColliderHandle) -> Pair {
    if a.into_raw_parts() <= b.into_raw_parts() {
        (a, b)
    } else {
        (b, a)
    }
}

/// Handles have no order of their own; their numbers do.
fn key(pair: &Pair) -> ((u32, u32), (u32, u32)) {
    (pair.0.into_raw_parts(), pair.1.into_raw_parts())
}
