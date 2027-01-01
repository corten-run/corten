# <a id="choice-locked-check"></a>**Checking and shipping use the lock; local builds update it.**

[Back to the design index](../design.md#choices)

`corten check` uses `--locked` on the full Cargo metadata it already reads, before formatting
or compiling, and on lint, build and tests. The starter Dockerfile and every example's also
build with `--locked` (the starter's build with a profile too, and its install of the
`corten` command, [Choice 69](069-profile-image.md)), and so does card-market's timed benchmark recipe, its download too
([#1584 card-market's image and its paired bench recipe still build without --locked](https://github.com/corten-run/corten/issues/1584)). A missing or stale lock is an error, not a successful check that silently
repairs the dependency graph and leaves CI's committed graph unchecked. Cargo finds the
workspace-root lock even from a member, including a library. The CLI does not require a
member-local lock or inspect Git's index: the developer commits the resolved lock.
A command that writes the manifest writes the lock to match: `corten new` and `corten ui add`
(when it adds `corten-ui`) run `cargo update --workspace` in the app's directory, which
honors Cargo's configuration there and adds what the lock lacks without moving the versions
a workspace's lock already has, so their output passes the check with no step between.
`corten dev`, `corten build` and ordinary Cargo builds keep Cargo's normal lock updates;
those are the edit loop, while a check verifies what is ready to commit and ship.
`corten build --locked` passes the flag to its builds, profiled or not, so Cargo fails them
when the lock is missing or needs updating.
Not chosen: an opt-in `corten check --locked` or an opt-out that lets CI silently repair
the graph; an additional metadata subprocess when the check already resolves metadata;
`cargo generate-lockfile` in `corten new`, which rebuilds an existing workspace lock with
every package at its newest version when the app is created as a member.

Stands on: reasoned (locking the existing resolution adds no Cargo invocation; using Cargo
rather than locating a lock ourselves preserves workspace semantics; a lock rewritten by
CI is not the lock an image receives); value (correctness before developer convenience,
one way to check and good defaults, README Values).

Revisit when: the check no longer reads full Cargo metadata before its other steps, or an
app needs to verify a graph without retaining a lock and cannot use ordinary Cargo checks,
or Cargo gains a lock-writing command that `corten new` should use instead.

Last checked: 2026-11-17, the check's metadata and Cargo-step order read at `7d9bbbf1e`;
2026-11-17, `corten new` then `corten check`, and `corten ui add --all` then `corten check`,
each with no step between, on the change after `dd4baf7a4`; 2026-11-17, Cargo 1.99.1 on a
new member of a workspace whose lock held `itoa` 1.0.0: `cargo generate-lockfile` moved it to
1.0.19, `cargo update --workspace` kept 1.0.0, and for a standalone app with no lock the two
wrote identical locks; 2026-11-20, each image's one build read as a locked release build by
`scripts/checks/images.test.mjs`, and card-market's timed recipe as a locked fetch and build by
`bench/fullstack/builds.test.mjs`, at `d8832da25`; 2026-11-20, the starter's image read by
the same test as two `RUN`s, each in its one shape: the install of the `corten` command,
locked, and the build, `cargo build` or `corten build`, locked either way, at `99c6ccc85`
merged with `4225a2837`.
