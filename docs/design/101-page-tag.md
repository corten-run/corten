# <a id="choice-page-tag"></a>**A long page is folded under a secret key before its tag's hash reads it.**

[Back to the design index](../design.md#choices)

A browser's page is hashed for its `ETag` on every request ([Limit 21](../design.md#limit-etag)). A body of
1,024 bytes or more (the size Corten compresses from) is read in blocks of 1,024 bytes. Each is
folded to 32: NH on 64-bit words, twice, the second time with the key moved on two words, and
zeros in place of the bytes missing from its last 16. The keyed hash reads the body's length,
then the folds in the body's place, then the headers. The folds' key is 1,040 bytes from the
system, not one more `RandomState`: two made on one thread have related keys. It is drawn as the
router is built: the start fails where the system has no random source, and on Linux waits where
the kernel's is not ready yet. A shorter body, and any body where a word is 32 bits, is hashed as
it is. `TagKey` in `crates/corten/src/cache.rs` is all of it.

For two bodies chosen independently of the key and of any tag, the folds add at most 2^-128 to
the chance of a match; bodies of different lengths differ in what the hash reads first. The tag
stays 64 bits. Bodies chosen after seeing tags are outside that bound. Section 8.3 of UMAC's
paper has one for them, and warns against such a hash with no nonce, which a tag cannot have:
the chance that two bodies' folds match grows with the square of the tags seen, and a match then
tells something of the key. That is so of two passes as of one. One would take less again, and
grow from 2^-64 for each pair in place of 2^-128.

The paper's attacks apply to this construction's Option-1 shape (`f_k'(g_k(x))`) and to NH:
a client that can choose pages and use conditional requests has the verification oracle those
attacks require. They do not make this 64-bit implementation practical. Their NH attack needs
about 2^w verification requests to recover a key-word relation and about t * 2^w to recover
t words; here w is 64 and one block has 128 message words. The type-III symmetry class they
describe has about 128 opportunities in the two shifted passes, and the zero-word class has
about 130, each over 2^64 possible word values. Thus the attack is a security boundary, not a
reason to reject this optimization: a 32-bit NH would not be acceptable, but this 64-bit one
is. The tag is not an authentication credential, so recovering the fold key would not grant
authorization; it could only make chosen ETag collisions easier. The independent outer
`RandomState` key remains the existing assumption for the tag, and the fold key is fresh from
the system rather than derived from it.

The Request Cost probe's page, 12,077 bytes, with a header line:

| Read by | Instructions | Time |
| --- | ---: | ---: |
| the keyed hash alone, as before | 30,824 | 1.65 µs |
| **two passes over 1,024 bytes** | **15,908** | **0.72 µs** |
| one pass over 1,024 bytes | 9,785 | 0.42 µs |
| one pass over 256 bytes | 14,861 | 0.56 µs |
| one pass over 128 bytes | 20,551 | 0.71 µs |
| the standard library's hasher in two lanes, a word to each in turn | 66,758 | 2.06 µs |
| the same in four lanes | 88,402 | 2.66 µs |
| SipHash 1-3 written out in four lanes | 33,046 | 1.40 µs |
| the last page kept and compared | 1,573 | 0.11 µs |

The lanes are the smaller change, with no arithmetic of Corten's own, and are slower: each word
is a call that keeps a count and a tail. The body is one write already, so none wider is left.
A checksum compression makes as it reads the page is not keyed. A tag made from the compressed
bytes would compress a page to answer it `304`. Keeping the last page to compare with holds a
body for each URL and visitor; a `Public` page is kept already
([Choice 70](070-kept-pages.md)) and hashed once.

Stands on: platform (Rust 1.100.1's `RandomState` keys a SipHash 1-3, and its documentation
promises resistance to chosen collisions and not the algorithm; SipHash's paper claims a
pseudorandom function from SipHash-2-4 up, and not for related keys); bet (an assumption, which
no source here proves: SipHash 1-3 behaves as a random function to those without its key. The
tag relied on it before. The key is related to the next `RandomState`s of the thread that builds
the router, the same `k1` and `k0` one apart, as before); measured (the table: instructions by
`perf stat`, from one log, and the median of 1,000 batches on one pinned thread of a Ryzen 9
9955HX that others shared, in three runs. Under 1,024 bytes the time is within 4 ns of before.
The probe's page to a browser took 204,072 instructions a request before and 189,069 after, its
`304` 70,090 and 55,121, and a two-byte text 19,063 and 19,101, in 24 rounds of 4,000 requests
to each build in turn. All of it is x86-64: aarch64 was not run); reasoned (NH's bounds, for one
length: Theorems 4.2 and 5.1 of
[UMAC's paper](https://web.cs.ucdavis.edu/~rogaway/papers/umac-full.pdf), its Proposition 6.1
for blocks, zeros and lengths, and its section 8.3 for a hash with no nonce); reasoned (Handschuh
and Preneel's [Key-Recovery Attacks on Universal Hash Function Based MAC Algorithms](https://iacr.org/archive/crypto2008/51570145/51570145.pdf), sections 2.3 and 3.1--3.2:
the attacks apply to Option 1 and NH, but their 2^w work is not practical at w = 64, as their
section 3.2 says); reasoned (the client can use `If-None-Match` as the equality oracle, but the
result is a cache collision rather than authentication, and the 64-bit word size keeps the
attack outside a practical budget); value (Value 1, and Value 6: one function, with no
dependency and no `unsafe`).

Revisit when: an analysis finds a practical chosen-page attack within 2^64 conditional requests,
or the tag is used as an authentication credential; the standard
library's hasher reads a 12 KB page in under one and a half times
the fold's instructions (1.9 now), or is no longer keyed; an analysis finds NH's bounds wrong or
tells SipHash 1-3 from a random function; the tag grows past 64 bits; or an app runs Corten
where a word is 32 bits, or on aarch64, and its pages' tags cost it time.

Last checked: 2026-12-30, the figures at `670931149a` with rustc 1.100.1, by the bench and logs
in `8d943943ca` (the tag `evidence/page-tag-folds-2`), and UMAC's and SipHash's papers.
