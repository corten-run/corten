//! How much stack reading a request's value has used: what bounds a type that holds itself in the
//! JSON and form readers. A value's levels are frames of the compiler's making, whose size no
//! type's size tells: it differs with the build, with what is inlined into what, and by a hundred
//! times from one type to another. So the readers look at the stack itself where they go into a
//! level, by the address of a local, taken as a number: nothing is read through it.

/// How many KiB of stack a read may have used where it goes into a level more than [`FREE_LEVELS`]
/// deep. Of the 2,048 a Tokio worker has, the look sees neither the level it lets a read into, with
/// the innermost value, nor the frames the read began in. The first took at most about 330 in a
/// release build, for an innermost value up to 32 KB, and about 600 in a debug build; the second 17
/// in a server of the default stages, 74 in a debug build (all measured). So a release build leaves
/// an app's own frames about 670.
const MAX_STACK: u32 = 1024;

/// The levels never refused for the stack they took: a type that does not hold itself is read as
/// it was, on a thread with room for it.
pub(crate) const FREE_LEVELS: u8 = 8;

/// Where the stack is in use to, in KiB, its low 32 bits: two of them are compared, and no stack is
/// near the 2 TiB at which that would mistake them.
#[derive(Clone, Copy)]
pub(crate) struct At(pub(crate) u32);

/// Where the stack is in use to, to within the caller's frame. `black_box` keeps the local a slot in
/// memory.
#[inline(always)]
pub(crate) fn here() -> At {
    let slot = 0u8;
    At((std::hint::black_box(&raw const slot).addr() >> 10) as u32)
}

/// Whether a read that began at `start` ([`here`]) may go into a level `depth` deep.
#[inline(always)]
pub(crate) fn fits(start: At, depth: u8) -> bool {
    depth <= FREE_LEVELS || within(start)
}

/// Whether a read that began at `start` has used at most [`MAX_STACK`]. Never inlined, so what it
/// measures includes the whole frame of the level that asks; cold, since few values are more than
/// [`FREE_LEVELS`] deep.
#[cold]
#[inline(never)]
fn within(start: At) -> bool {
    looks(start)
}

/// The same from the caller's own frame: for a caller that is never inlined itself.
#[inline(always)]
pub(crate) fn looks(start: At) -> bool {
    // Either way round, whichever way the stack grows.
    here().0.wrapping_sub(start.0).wrapping_add(MAX_STACK) <= 2 * MAX_STACK
}
