# Go benchmark version refresh

## Alpine 3.25.1 rebuild, 2026-12-22

Both Gin recipes move the builder index from
`sha256:116c17d8c68fa18fe4d06e6701246279c4640780f2b45d91282fa33b3bc8e3b1` to
`sha256:8a75a689dd0c842764e6df05ff6d8a06fd2c2824f3668352f747bef28e6b39fa`.
Docker Hub reports the new index pushed at 2026-12-17T19:23Z, past the
2026-12-19T14:15:10Z cutoff. The rebuild changes the future builder OS input,
not the Go version or module locks. Earlier results keep their measured
inputs, and no performance claim is made.

## Alpine 3.25 builder for Gin

Checked 2026-12-11 against the [official Go image on Docker Hub](https://hub.docker.com/v2/repositories/library/golang/tags/1.27.5-alpine3.25).
The Fullstack and Live Gin recipes use the same pinned builder index:

| Before | Selected |
| --- | --- |
| `golang:1.27.5-alpine3.24@sha256:b06f2e2c1335c73a9a528db388690cf5190e2d93d1352bfe962ddd2cfc21b968` | `golang:1.27.5-alpine3.25@sha256:116c17d8c68fa18fe4d06e6701246279c4640780f2b45d91282fa33b3bc8e3b1` |

The registry returned the same index for `1.27.5-alpine`. Its linux/amd64
manifest is `sha256:8880bf9b77fb0f31eaf36b526f5a11eeaa808318e3d54468af6ec8771f2229fb`;
the config records `GOLANG_VERSION=1.27.5` and an Alpine 3.25.0 minirootfs.

This changes the builder OS for future builds, not the Go version or the Go
module locks. Both recipes build with `CGO_ENABLED=0` and copy the binary into
the same pinned Debian trixie runtime as before. Fullstack also needs Debian's
`date +%s%N` for its cold-start probe; switching the runtime to Alpine would
change that contract. Keep existing images, measurements and replay inputs on
their recorded source. The builder pin does not imply identical binaries or a
performance change.
