#!/bin/sh
# Runs on the machine as `deploy`. The workflow sends it over SSH on every deploy
# (.github/workflows/site.yml), so the machine always runs the copy of the commit it is given:
#   sh -s install <release directory> <name:sha256> ...
#       put the uploaded binaries in place, if each is whole: the site's alone, or the site's and
#       the six examples'
#   sh -s serve <release directory>
#       point `current` at a release and restart the site, and each example this machine serves
#       that the release has
#   sh -s ready
#       whether each example this machine serves answers ready at its own name, asked through
#       nginx from the machine itself; says which one does not
#   sh -s prune
#       remove all but the newest three releases, never the one served, and what a deploy that
#       stopped at its upload left
set -eu
root=/opt/corten-site

case ${1:-} in
install)
    release=${2:?a release directory}
    shift 2
    [ "$#" = 1 ] || [ "$#" = 7 ] || { echo "one or seven name:sha256 binaries are required" >&2; exit 2; }
    # Each is checked before any is put in place, so a release is whole or holds no binary
    # (and prune removes it).
    names=''
    for expected in "$@"; do
        name=${expected%%:*}
        sum=${expected#*:}
        case $name in
        corten-site | watchlist | card-market | seller-desk | deck-builder | ui-gallery | auction-room) ;;
        *) echo "unknown release binary: $name" >&2; exit 2 ;;
        esac
        case " $names " in
        *" $name "*) echo "binary $name was named more than once" >&2; exit 2 ;;
        esac
        upload="$release/$name.new"
        [ -f "$upload" ] || { echo "nothing was uploaded for $name" >&2; exit 1; }
        if [ "$(sha256sum "$upload" | cut -d' ' -f1)" != "$sum" ]; then
            rm -f "$upload"
            echo "the upload to $release is not the $name binary that was built" >&2
            exit 1
        fi
        names="$names $name"
    done
    case " $names " in
    *" corten-site "*) ;;
    *) echo "the site's binary is not among them" >&2; exit 2 ;;
    esac
    for name in $names; do
        chmod 755 "$release/$name.new"
        mv "$release/$name.new" "$release/$name"
    done
    ;;
serve)
    release=${2:?a release directory}
    [ -x "$release/corten-site" ] || { echo "no corten-site binary in $release" >&2; exit 1; }
    # The newest release is the one served last, whatever commit it holds.
    touch "$release"
    ln -sfn "$release" "$root/next"
    mv -T "$root/next" "$root/current"
    sudo /usr/bin/systemctl restart corten-site.service
    # An example this machine serves has an environment file (provision.sh). A release from
    # before the examples has no binary for one, and is put back all the same: the example is
    # left running as it is, its unit does not start it again from that release (its
    # condition), and the deploy after restarts it.
    for name in watchlist card-market seller-desk deck-builder ui-gallery auction-room; do
        if [ -e "/etc/corten-$name.env" ] && [ -x "$release/$name" ]; then
            sudo /usr/bin/systemctl restart "corten-$name.service"
        fi
    done
    ;;
ready)
    # An example this machine serves has an environment file (provision.sh), which names it. It
    # is asked here, at its name through nginx on this machine, so the answer comes with the
    # certificate nginx serves for that name and from the example nginx sends it on to, and
    # nothing outside the machine stands in the way: not DNS, and not the examples' counts of
    # requests in flight, which nginx keeps no count of for a request from here (nginx.conf).
    # Anyone could fill those from outside, and every deploy would then be put back. The first
    # that does not answer 200 is named, and the rest are not asked.
    command -v curl > /dev/null || { echo "curl is not installed, so no example can be asked" >&2; exit 1; }
    for name in watchlist card-market seller-desk deck-builder ui-gallery auction-room; do
        [ -e "/etc/corten-$name.env" ] || continue
        host=$(sed -n 's/^HOSTS=//p' "/etc/corten-$name.env")
        [ -n "$host" ] || { echo "/etc/corten-$name.env names no host" >&2; exit 1; }
        code=
        code=$(curl -fsS --max-time 5 -o /dev/null -w '%{http_code}' --resolve "$host:443:127.0.0.1" \
            "https://$host/health/ready" 2>/dev/null) || true
        [ "$code" = 200 ] || { echo "$host is not ready (${code:-no answer})" >&2; exit 1; }
    done
    ;;
prune)
    served=$(readlink "$root/current")
    cd "$root/releases"
    # A directory with no binary in it is what a deploy that stopped at its upload left behind.
    for each in *; do
        [ -d "$each" ] || continue
        [ -x "$each/corten-site" ] || rm -rf -- "$root/releases/$each"
    done
    ls -1t | tail -n +4 | while read -r old; do
        [ -n "$old" ] || continue
        [ "$root/releases/$old" = "$served" ] || rm -rf -- "$root/releases/$old"
    done
    ;;
*)
    echo "usage: install <release directory> <name:sha256> ... | serve <release directory> | ready | prune" >&2
    exit 2
    ;;
esac
