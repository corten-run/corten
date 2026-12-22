#!/usr/bin/env bash
# The declared run: for each encoding, glibc against itself, then glibc against the image's
# jemalloc settings, 200 recorded pairs each after one that is not; then a longer page, 40 pairs.
set -uo pipefail
I=corten-card-market-tc; F=/root/fixtures-sizes; O=/root/results; mkdir -p "$O"
sysctl -qw kernel.perf_event_paranoid=-1
echo running > "$O/status"; date -u +%FT%TZ > "$O/started.utc"
{ date -u; uname -r; lscpu | grep -E "Model name|^CPU\(s\)|Thread"; docker --version; wrk -v 2>&1 | head -1; perf --version; sha256sum /root/server.bin; docker image inspect -f "{{.Id}} {{json .Config.Env}}" "$I"; docker run --rm --entrypoint sh "$I" -c 'dpkg-query -W libjemalloc2 libc6'; git -C /root/corten-tc rev-parse HEAD; cut -d' ' -f1-3 /proc/loadavg; } > "$O/host.txt" 2>&1
one() { # name encoding
    A=glibc B=glibcb bash /root/pair.sh "$I" "$F/n1" "$2" 201 "$O/aa-item-$1.log"
    A=glibc B=image bash /root/pair.sh "$I" "$F/n1" "$2" 201 "$O/item-$1.log"
}
one identity "identity"
one browser "gzip, deflate, br, zstd"
one br "br"
A=glibc B=image bash /root/pair.sh "$I" "$F/n20" "br" 41 "$O/long-br.log"
A=glibc B=image bash /root/pair.sh "$I" "$F/n20" "gzip, deflate, br, zstd" 41 "$O/long-browser.log"
date -u +%FT%TZ > "$O/ended.utc"; echo done > "$O/status"
