#!/bin/sh
# The nginx configuration provision.sh writes, read by Ubuntu's nginx, run as root in a container
# by the Site machine workflow's check and never on a machine: it installs nginx and writes under
# /etc.
#   docker run --rm -v "$PWD/examples/corten-site/deploy:/deploy:ro" ubuntu:26.04 sh /deploy/nginx.test.sh
# Only the lines that write it are run, cut out of the script from the comment before them to
# `nginx -t`, under a certificate made here for the names.
set -eu

[ -e /.dockerenv ] || { echo "run this in a container: it installs nginx and writes under /etc" >&2; exit 1; }
here=$(cd "$(dirname "$0")" && pwd)
export DEBIAN_FRONTEND=noninteractive
apt-get -o Acquire::Retries=3 update > /dev/null
apt-get -o Acquire::Retries=3 install -y --no-install-recommends nginx openssl curl > /dev/null
sed -n '/^# `_`, which is no host.s name/,/^nginx -t$/p' "$here/provision.sh" > /tmp/nginx-lines
mkdir -p /etc/letsencrypt/live/site.test
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj /CN=site.test \
    -keyout /etc/letsencrypt/live/site.test/privkey.pem -out /etc/letsencrypt/live/site.test/fullchain.pem 2> /dev/null

failed=0
# is <what is expected> <a command that succeeds when it is so>
is() {
    what=$1
    shift
    if "$@" > /dev/null 2>&1; then echo "ok    $what"; else echo "FAILS $what"; failed=1; fi
}
# reads <the names that redirect> <the example names>: nginx reads what provision.sh writes for
# them, with no warning
reads() {
    here=$here domain=site.test redirects=$1 examples=$2 sh -eu /tmp/nginx-lines > /tmp/said 2>&1 || return 1
    ! grep -q '\[warn\]' /tmp/said
}
routes() { grep -qF "$1" /etc/nginx/sites-available/corten-site; }

is "the lines that write nginx's configuration are found in provision.sh" grep -q 'nginx -t' /tmp/nginx-lines
is "nginx reads the site's configuration with no names that redirect and no examples" reads '' ''
is "  and with names that redirect" reads 'www.site.test site.example' ''
is "  and with examples" reads '' 'watchlist.site.test auction-room.site.test'
is "    each sent on to its own port" routes 'watchlist.site.test 127.0.0.1:3101;'
is "    the other too" routes 'auction-room.site.test 127.0.0.1:3106;'
is "    and no other" sh -c '! grep -q card-market /etc/nginx/sites-available/corten-site'
is "  and with both, all six examples among them" reads 'www.site.test' \
    'watchlist.site.test card-market.site.test seller-desk.site.test deck-builder.site.test ui-gallery.site.test auction-room.site.test'

# What nginx sends an example, served: a stand-in on the watchlist's port answers with the
# Accept-Encoding it was sent. A stream is sent none, so the example answers it uncompressed and
# holds no coder for it; anything else is sent on as the browser asked.
cat > /etc/nginx/conf.d/corten-site-test.conf <<'EOF'
server {
    listen 127.0.0.1:3101;
    location / { return 200 "[$http_accept_encoding]"; }
}
EOF
# sent <what the stand-in should say> <curl's arguments>...
sent() {
    expected=$1
    shift
    [ "$(curl -sk --max-time 5 --resolve watchlist.site.test:443:127.0.0.1 -H 'accept-encoding: gzip, zstd' "$@")" = "$expected" ]
}
is "nginx reads the configuration with the watchlist alone" reads '' 'watchlist.site.test'
is "  and serves it" nginx
is "  a page is sent on as the browser asked" sent '[gzip, zstd]' https://watchlist.site.test/
is "  a path with live in a word is too" sent '[gzip, zstd]' https://watchlist.site.test/delivery
is "  an event stream is sent with none" sent '[]' -H 'accept: text/event-stream' https://watchlist.site.test/me/notices
is "  a path with live as a part of it with none, whatever the browser asked" sent '[]' https://watchlist.site.test/feed/stocks/live
is "    one that starts with it" sent '[]' https://watchlist.site.test/live/trades
is "    and one that ends -live" sent '[]' https://watchlist.site.test/dialog-draw-live
is "  a WebSocket's handshake with none" sent '[]' --http1.1 -H 'upgrade: websocket' -H 'connection: upgrade' https://watchlist.site.test/quotes
nginx -s stop > /dev/null 2>&1 || true
[ "$failed" = 0 ] || { cat /tmp/said; exit 1; }
echo "nginx reads the configuration provision.sh writes, with and without examples and names that redirect, and sends an example's streams uncompressed"
