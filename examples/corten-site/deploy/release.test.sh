#!/bin/sh
# What release.sh, which a deploy runs on the machine, puts in place, serves and refuses, run in a
# container by the Site machine workflow's check and never on a machine: it writes under /etc
# and /opt.
#   docker run --rm -v "$PWD/examples/corten-site/deploy:/deploy:ro" ubuntu:26.04 sh /deploy/release.test.sh
# sudo is a stand-in that says what it was asked to run, and curl one that says what it was asked
# and answers each name with the status /tmp/answers gives it.
set -eu

[ -e /.dockerenv ] || { echo "run this in a container: it writes under /etc and /opt" >&2; exit 1; }
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p /tmp/bin /opt/corten-site/releases
cat > /tmp/bin/sudo <<'EOF'
#!/bin/sh
echo "$*" >> /tmp/sudo
EOF
cat > /tmp/bin/curl <<'EOF'
#!/bin/sh
echo "$*" >> /tmp/curl
for arg in "$@"; do url=$arg; done
host=${url#https://}
host=${host%%/*}
code=$(sed -n "s/^$host //p" /tmp/answers)
# As curl -f -w '%{http_code}': 000 for no answer, and a failure from 400 up.
[ -n "$code" ] || { printf 000; exit 7; }
printf '%s' "$code"
[ "$code" -lt 400 ]
EOF
chmod 755 /tmp/bin/sudo /tmp/bin/curl
PATH=/tmp/bin:$PATH
releases=/opt/corten-site/releases
all='corten-site watchlist card-market seller-desk deck-builder ui-gallery auction-room'

failed=0
# is <what is expected> <a command that succeeds when it is so>
is() {
    what=$1
    shift
    if "$@" > /dev/null 2>&1; then echo "ok    $what"; else echo "FAILS $what"; failed=1; fi
}
fails() { ! "$@"; }
# refused <what it says> <a command>: the command fails, saying so
refused() {
    said=$1
    shift
    "$@" 2> /tmp/said && return 1
    grep -q "$said" /tmp/said
}
machine() { sh "$here/release.sh" "$@"; }
# upload <release> <name>...: what a deploy copies over, each beside where it goes
upload() {
    dir=$1
    shift
    mkdir -p "$dir"
    for name in "$@"; do
        printf '#!/bin/sh\n# the %s binary\n' "$name" > "$dir/$name.new"
    done
}
# install_with <release> <name>...: release.sh install, given each name with its upload's sum
install_with() {
    dir=$1
    shift
    for name in "$@"; do
        set -- "$@" "$name:$(sha256sum "$dir/$name.new" | cut -d' ' -f1)"
        shift
    done
    machine install "$dir" "$@"
}
# placed <release> <name>...: each binary in place and no upload left beside it
placed() {
    dir=$1
    shift
    for name in "$@"; do
        [ -x "$dir/$name" ] && [ ! -e "$dir/$name.new" ] || return 1
    done
}
# none_placed <release>: no binary in place, so prune removes the release
none_placed() { [ -z "$(find "$1" -type f ! -name '*.new')" ]; }
asked() { grep -qx "$1" /tmp/sudo; }
asked_only() { [ "$(grep -c . /tmp/sudo)" = "$1" ]; }
serve() { rm -f /tmp/sudo; machine serve "$1"; }
served() { [ "$(readlink /opt/corten-site/current)" = "$1" ]; }
asked_curl() { grep -qF -- "$1" /tmp/curl; }

# shellcheck disable=SC2086 # one name a word
{
    upload $releases/one corten-site
    is "the site's binary alone is put in place" install_with $releases/one corten-site
    is "  and is there" placed $releases/one corten-site

    upload $releases/seven $all
    is "the site's and the six examples' binaries are put in place" install_with $releases/seven $all
    is "  and are there" placed $releases/seven $all

    upload $releases/two corten-site watchlist
    is "two binaries are refused" refused 'one or seven' install_with $releases/two corten-site watchlist
    is "  and neither is put in place" none_placed $releases/two

    upload $releases/example watchlist
    is "an example's binary without the site's is refused" refused "the site's binary is not among them" install_with $releases/example watchlist
    is "  and is not put in place" none_placed $releases/example

    upload $releases/other corten-site
    is "a binary of a name not known is refused" refused 'unknown release binary: other' machine install $releases/other \
        other:0 corten-site:0 watchlist:0 card-market:0 seller-desk:0 deck-builder:0 ui-gallery:0
    is "  and nothing is put in place" none_placed $releases/other

    upload $releases/twice corten-site watchlist card-market seller-desk deck-builder ui-gallery
    is "a name given twice is refused" refused 'more than once' install_with $releases/twice corten-site corten-site watchlist card-market seller-desk deck-builder ui-gallery
    is "  and nothing is put in place" none_placed $releases/twice

    upload $releases/cut $all
    good=$(sha256sum $releases/cut/corten-site.new | cut -d' ' -f1)
    is "an upload that is not the binary built is refused" refused 'is not the watchlist binary' machine install $releases/cut \
        corten-site:$good watchlist:0 card-market:0 seller-desk:0 deck-builder:0 ui-gallery:0 auction-room:0
    is "  that upload is removed" fails test -e $releases/cut/watchlist.new
    is "  and none is put in place, the whole ones either" none_placed $releases/cut

    # The machine serves two of the examples (provision.sh writes their environment files).
    rm -f /etc/corten-*.env
    echo HOSTS=watchlist.site.test > /etc/corten-watchlist.env
    echo HOSTS=card-market.site.test > /etc/corten-card-market.env
    is "the release with every binary is served" serve $releases/seven
    is "  and is the one current points at" served $releases/seven
    is "  the site is restarted" asked '/usr/bin/systemctl restart corten-site.service'
    is "  each example the machine serves" asked '/usr/bin/systemctl restart corten-watchlist.service'
    is "    the other one" asked '/usr/bin/systemctl restart corten-card-market.service'
    is "  and no other" asked_only 3
    is "a release with the site's binary alone is served, as when one from before the examples is put back" serve $releases/one
    is "  and is the one current points at" served $releases/one
    is "  the site is restarted" asked '/usr/bin/systemctl restart corten-site.service'
    is "  and no example, as it has none of their binaries" asked_only 1
    is "a release without the site's binary is refused" refused 'no corten-site binary' serve $releases/example
    is "  and the one served stays" served $releases/one
    is "  and nothing is restarted" fails test -e /tmp/sudo

    # ready: each example the machine serves asked at its name through nginx on the machine.
    printf '%s\n' 'watchlist.site.test 200' 'card-market.site.test 200' 'seller-desk.site.test 200' > /tmp/answers
    rm -f /tmp/curl
    is "each example the machine serves answering 200 is ready" machine ready
    is "  the watchlist asked at its name, through nginx here" asked_curl '--resolve watchlist.site.test:443:127.0.0.1 https://watchlist.site.test/health/ready'
    is "  the card market too" asked_curl '--resolve card-market.site.test:443:127.0.0.1 https://card-market.site.test/health/ready'
    is "  and no example it does not serve" fails grep -q seller-desk /tmp/curl
    is "  checking the certificate nginx serves for that name" fails grep -qE -- '(^| )(-k|--insecure)( |$)' /tmp/curl
    is "  each asked within 5 seconds, failing on an error status" sh -c '[ "$(grep -c -- "-fsS --max-time 5 " /tmp/curl)" = 2 ]'
    printf '%s\n' 'watchlist.site.test 200' 'card-market.site.test 429' > /tmp/answers
    is "one answered 429, as nginx refuses one over its counts, is not ready, and is named" refused 'card-market.site.test is not ready (429)' machine ready
    printf '%s\n' 'watchlist.site.test 302' 'card-market.site.test 200' > /tmp/answers
    is "one answered other than 200 is not ready" refused 'watchlist.site.test is not ready (302)' machine ready
    printf '%s\n' 'watchlist.site.test 200' > /tmp/answers
    is "one that does not answer is not ready" refused 'card-market.site.test is not ready (000)' machine ready
    echo PORT=3101 > /etc/corten-watchlist.env
    is "an environment file that names no host is refused" refused 'names no host' machine ready
    rm -f /etc/corten-*.env /tmp/curl
    is "a machine that serves no example is ready" machine ready
    is "  and asks nothing" fails test -e /tmp/curl
}

[ "$failed" = 0 ] || exit 1
echo "release.sh puts a whole release in place, restarts what it serves from it, and asks each example it serves whether it is ready"
