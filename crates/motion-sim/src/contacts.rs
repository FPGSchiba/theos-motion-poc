//! The contacts of a step (§6.4), read from Rapier as records of the episode contract.

use motion_formats::episode::{Contact, ContactOther};
use rapier3d::prelude::{ColliderHandle, ContactManifold, ContactPair, PhysicsWorld};

/// Writes the contacts of the last step into `out`; what was in `out` is dropped.
///
/// `colliders` are the parts, in body order. Only contacts among them and with `ground` are read,
/// and of those only the ones that pushed: with an impulse above 0. The points are on the surface
/// of `part`. The order is by `part`, then `Ground` before
/// the other parts by index, then as Rapier lists them.
///
/// Rapier fixes the point to the part when it finds the contact, and it then moves with the part.
/// On bumpy ground and between parts Rapier reuses a contact for some steps, so a point can be a
/// few steps old.
pub fn read(
    world: &PhysicsWorld,
    colliders: &[ColliderHandle],
    ground: ColliderHandle,
    out: &mut Vec<Contact>,
) {
    out.clear();
    for pair in world.contact_pairs() {
        if let Some(sides) = Sides::of(pair, colliders, ground) {
            // Rapier merges contacts; the impulses are only in the manifolds it solved.
            for manifold in pair.solver_manifolds() {
                out.extend(pushing(world, manifold, sides));
            }
        }
    }
    out.sort_by_key(|contact| (contact.part, other_key(contact.other)));
}

/// Who touches in a pair of colliders.
#[derive(Clone, Copy)]
struct Sides {
    part: u32,
    other: ContactOther,
    /// Whether `part` is the first collider of the pair.
    part_is_first: bool,
}

impl Sides {
    /// `None` when the pair is not one of two parts or of a part and the ground.
    fn of(
        pair: &ContactPair,
        colliders: &[ColliderHandle],
        ground: ColliderHandle,
    ) -> Option<Self> {
        let find = |collider| find(collider, colliders, ground);
        let (first, second) = (find(pair.collider1)?, find(pair.collider2)?);
        let (part, other, part_is_first) = match (first, second) {
            (ContactOther::Part(a), ContactOther::Part(b)) if b < a => (b, first, false),
            (ContactOther::Part(a), _) => (a, second, true),
            (ContactOther::Ground, ContactOther::Part(b)) => (b, first, false),
            (ContactOther::Ground, ContactOther::Ground) => return None,
        };
        Some(Self {
            part,
            other,
            part_is_first,
        })
    }
}

/// What a collider is: the ground, a part, or neither.
fn find(
    collider: ColliderHandle,
    colliders: &[ColliderHandle],
    ground: ColliderHandle,
) -> Option<ContactOther> {
    if collider == ground {
        return Some(ContactOther::Ground);
    }
    let mut parts = (0..).zip(colliders);
    parts
        .find(|&(_, &part)| part == collider)
        .map(|(index, _)| ContactOther::Part(index))
}

/// The contacts of a manifold with an impulse above 0.
fn pushing(
    world: &PhysicsWorld,
    manifold: &ContactManifold,
    sides: Sides,
) -> impl Iterator<Item = Contact> {
    let data = &manifold.data;
    // Rapier's normal points from the first collider to the second.
    let normal = if sides.part_is_first {
        -data.normal
    } else {
        data.normal
    };
    data.solver_contacts.iter().filter_map(move |contact| {
        let [index] = contact.contact_indices();
        let impulse = manifold
            .points
            .get(usize::try_from(index).ok()?)?
            .data
            .impulse;
        // Rapier keeps the points in the frames of the bodies; this carries them to the poses after
        // the step.
        let (on_first, on_second) = data.solver_contact_world_points(contact, &world.bodies);
        let point = if sides.part_is_first {
            on_first
        } else {
            on_second
        };
        (impulse > 0.0).then(|| Contact {
            part: sides.part,
            other: sides.other,
            point: point.to_array(),
            normal: normal.to_array(),
            impulse,
        })
    })
}

/// Sorts `Ground` before every part.
fn other_key(other: ContactOther) -> Option<u32> {
    match other {
        ContactOther::Ground => None,
        ContactOther::Part(index) => Some(index),
    }
}
