//! The seed of an episode.

use sha2::{Digest, Sha256};

/// The seed of one episode: the first 8 bytes, little-endian, of SHA-256 over the base seed, the
/// environment index and the episode index, each as a little-endian `u64`.
///
/// It depends on nothing else, so an episode is the same in a batch of any size and on any number
/// of threads, and no version of a random-number crate can change it.
#[must_use]
pub fn episode_seed(base_seed: u64, environment: u64, episode: u64) -> u64 {
    let mut hash = Sha256::new();
    for value in [base_seed, environment, episode] {
        hash.update(value.to_le_bytes());
    }
    let digest = hash.finalize();
    let mut first = [0_u8; 8];
    first.copy_from_slice(&digest[..8]);
    u64::from_le_bytes(first)
}
#[cfg(test)]
mod tests {
    use super::*;

    // AC: MP-05.4
    #[test]
    fn episode_seeds_never_change() {
        // Computed apart from this code:
        // python3 -c 'import hashlib,struct;b,i,e=7,3,0;print(hex(int.from_bytes(
        //   hashlib.sha256(struct.pack("<3Q",b,i,e)).digest()[:8],"little")))'
        let stored = [
            ((0, 0, 0), 0xde56_b2b6_cf8e_909d_u64),
            ((7, 3, 0), 0x5604_91a8_57ee_8522),
            ((7, 3, 1), 0x929c_8f4f_5cfb_e2de),
            ((u64::MAX, 1023, 5), 0x891f_dd0d_3152_38ac),
        ];
        for ((base, environment, episode), seed) in stored {
            assert_eq!(episode_seed(base, environment, episode), seed);
        }
    }

    // AC: MP-05.4
    #[test]
    fn base_environment_and_episode_all_matter() {
        let all = [
            episode_seed(1, 2, 3),
            episode_seed(2, 1, 3),
            episode_seed(1, 3, 2),
            episode_seed(3, 2, 1),
            episode_seed(2, 3, 1),
            episode_seed(3, 1, 2),
        ];
        for (index, seed) in all.iter().enumerate() {
            assert!(!all[index + 1..].contains(seed));
        }
    }
}
