#!/bin/sh
# Runs on the machine as `deploy`. The workflow sends it over SSH on every deploy
# (.github/workflows/site.yml), so the machine always runs the copy of the commit it is given:
#   sh -s install <release directory> <name:sha256> ...
#                                                put every uploaded binary in place, if it is whole
#   sh -s serve <release directory>              point `current` at a release and restart its services
#   sh -s prune                                  remove all but the newest three releases, never the one served,
#                                                and what a deploy that stopped at its upload left
set -eu
root=/opt/corten-site

case ${1:-} in
install)
    release=${2:?a release directory}
    shift 2
    [ "$#" = 1 ] || [ "$#" = 7 ] || { echo "one or seven name:sha256 binaries are required" >&2; exit 2; }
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
            echo "the upload to $release is not the $name binary that was built" >&2
            exit 1
        fi
        names="$names $name"
    done
    for name in $names; do
        chmod 755 "$release/$name.new"
        mv "$release/$name.new" "$release/$name"
    done
    ;;
serve)
    release=${2:?a release directory}
    [ -x "$release/corten-site" ] || { echo "no corten-site binary in $release" >&2; exit 1; }
    for name in watchlist card-market seller-desk deck-builder ui-gallery auction-room; do
        if [ -e "/etc/corten-$name.env" ] && [ ! -x "$release/$name" ]; then
            echo "no $name binary in $release" >&2
            exit 1
        fi
    done
    # The newest release is the one served last, whatever commit it holds.
    touch "$release"
    ln -sfn "$release" "$root/next"
    mv -T "$root/next" "$root/current"
    sudo /usr/bin/systemctl restart corten-site.service
    for name in watchlist card-market seller-desk deck-builder ui-gallery auction-room; do
        if [ -e "/etc/corten-$name.env" ]; then
            sudo "/usr/bin/systemctl" restart "corten-$name.service"
        fi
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
    echo "usage: install <release directory> <sha256> | serve <release directory> | prune" >&2
    exit 2
    ;;
esac
