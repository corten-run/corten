# json-size-per-thread-3

corten-run/corten#3428's third plan, declared before any of its turns. The two-worker `rowsmix` of
`json-size-per-thread-2` was incomplete: in three of its placements one of the two per-core workers
served no request in a turn, which fails the kit's check that each serves at least 10%, so neither
comparison has a bound (`../json-size-per-thread-2/run`). This plan reads the same `rowsmix` route
on one per-core worker, where that check does not apply, with the same class, K, R, A/A and margin
and a new seed, 2026121715. The probe is `json-size-per-thread-2`'s, file for file.

The kit's answer checks see only the route's fixed 50-row prefix; the mixed sizes under timed load
are not byte-checked by the kit. Base and head serve the same sequence because they run the same
probe code. Outside the kit, each side's unpadded binary at this plan's base and head, started on
one worker, gave the same first 300 answers on one connection, SHA-256
`e94e1a0c0d9c2549795daf224ab95a58457836a33e47c210fbccc057e4b9d8ec`
(`../json-size-value-2/run/pre-checks`).
