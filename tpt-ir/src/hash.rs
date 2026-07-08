/// Minimal dependency-free FNV-1a 64-bit hash, used for [`crate::Module::content_hash`].
/// Not cryptographic; only needed to detect structural changes between builds.
pub fn fnv1a(bytes: &[u8]) -> u64 {
    const OFFSET_BASIS: u64 = 0xcbf29ce484222325;
    const PRIME: u64 = 0x100000001b3;
    let mut hash = OFFSET_BASIS;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(PRIME);
    }
    hash
}
