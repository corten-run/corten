pub(crate) static TAG_KEY: std::sync::LazyLock<TagKey> = std::sync::LazyLock::new(|| {
    let mut fold = [[0; 8]; FOLD_KEY];
    getrandom::fill(fold.as_flattened_mut()).expect("the OS random source is available");
    TagKey { hash: std::hash::RandomState::new(), fold: fold.map(u64::from_ne_bytes) }
});
pub(crate) struct TagKey {
    hash: std::hash::RandomState,
    /// [`fold`]'s, from the system: two `RandomState`s of one thread have related keys.
    fold: [u64; FOLD_KEY],
}
const FOLD_KEY: usize = FOLD_BLOCK / 8 + 2;
const FOLD_BLOCK: usize = 1024;
const FOLD_FROM: usize = if cfg!(target_pointer_width = "64") { 1024 } else { usize::MAX };
impl TagKey {
    /// The keyed hash of a body and its length, for [`tagged`] to add the headers to. It reads a
    /// long body's folds in the body's place, in half the instructions
    /// (docs/design.md#choice-page-tag).
    pub(crate) fn read(&self, body: &[u8]) -> std::hash::DefaultHasher {
        use std::hash::{BuildHasher, Hasher};
        let mut hasher = self.hash.build_hasher();
        // The length first, so no body and headers read as another body and fewer headers, and
        // no body's folds as those of the same body and a zero.
        hasher.write_usize(body.len());
        if body.len() < FOLD_FROM {
            hasher.write(body);
        } else {
            for block in body.chunks(FOLD_BLOCK) {
                hasher.write(&fold(block, &self.fold));
            }
        }
        hasher
    }
}
fn fold(block: &[u8], key: &[u64; FOLD_KEY]) -> [u8; 32] {
    let product = |pair: &[u8; 16], key: &[u64; 2]| {
        let pair = u128::from_le_bytes(*pair);
        u128::from((pair as u64).wrapping_add(key[0])) * u128::from(((pair >> 64) as u64).wrapping_add(key[1]))
    };
    let (pairs, rest) = block.as_chunks::<16>();
    let (keys, _) = key.as_chunks::<2>();
    let (mut first, mut second) = (0u128, 0u128);
    for ((pair, key), moved) in pairs.iter().zip(keys).zip(&keys[1..]) {
        first = first.wrapping_add(product(pair, key));
        second = second.wrapping_add(product(pair, moved));
    }
    if !rest.is_empty() {
        let mut last = [0; 16];
        last[..rest.len()].copy_from_slice(rest);
        first = first.wrapping_add(product(&last, &keys[pairs.len()]));
        second = second.wrapping_add(product(&last, &keys[pairs.len() + 1]));
    }
    let mut folded = [0; 32];
    folded[..16].copy_from_slice(&first.to_le_bytes());
    folded[16..].copy_from_slice(&second.to_le_bytes());
    folded
}
