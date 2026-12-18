#!/bin/sh
# What a new machine does with what the machine before it handed over (boot.sh's take_over), run
# as root in a container by the Site machine workflow's check and never on a machine: it makes a
# user and writes under /etc, /opt and /var/lib.
#   docker run --rm -v "$PWD/examples/corten-site/deploy:/deploy:ro" ubuntu:26.04 sh /deploy/infra/boot.test.sh
# Only boot.sh's functions are run here, cut out of it from `held` to the comment after
# `take_over`: the rest installs packages and waits for DNS. openssl, systemctl and provision.sh
# are stand-ins that say what they were asked: the certificate's names are the ones in
# /tmp/names, and provision.sh writes the environment file of each example it is given, as the
# real one does.
# The variables set below are read by the lines cut out of boot.sh, which shellcheck does not see.
# shellcheck disable=SC2034,SC1091
set -eu

[ -e /.dockerenv ] || { echo "run this in a container: it makes a user and writes under /etc, /opt and /var/lib" >&2; exit 1; }
here=$(cd "$(dirname "$0")" && pwd)
sed -n '/^held() {/,/^# The site first/p' "$here/boot.sh" > /tmp/boot-lines
sed -n '/^listed() /p; /^given_are_held() /p' "$here/boot.sh" >> /tmp/boot-lines

mkdir -p /tmp/bin /root/deploy
cat > /tmp/bin/openssl <<'EOF'
#!/bin/sh
# As openssl x509 -noout -ext subjectAltName prints the names.
echo 'X509v3 Subject Alternative Name: '
printf '    %s\n' "$(sed 's/^/DNS:/' /tmp/names | paste -sd, - | sed 's/,/, /g')"
EOF
cat > /tmp/bin/systemctl <<'EOF'
#!/bin/sh
echo "$*" >> /tmp/systemctl
EOF
cat > /root/deploy/provision.sh <<'EOF'
#!/bin/sh
printf '%s\n' "$@" > /tmp/provision
for name in $6; do
    : > "/etc/corten-${name%%.*}.env"
done
EOF
chmod 755 /tmp/bin/openssl /tmp/bin/systemctl
PATH=/tmp/bin:$PATH
id deploy > /dev/null 2>&1 || useradd --create-home --shell /bin/sh deploy
install -d -o deploy -g deploy /opt/corten-site
runuser -u deploy -- mkdir -p -m 755 /opt/corten-site/releases

# The values main.tf writes in site.conf, and the directory handover.sh fills.
domain=site.test email=someone@site.test machine='a machine'
handed=/var/lib/corten-site-handover
. /tmp/boot-lines

failed=0
# is <what is expected> <a command that succeeds when it is so>
is() {
    what=$1
    shift
    if "$@" > /dev/null 2>&1; then echo "ok    $what"; else echo "FAILS $what"; failed=1; fi
}
fails() { ! "$@"; }
# handed_over <the names on the old machine's certificate> <the binaries in its release>
handed_over() {
    rm -rf "$handed" /opt/corten-site/current /etc/corten-*.env /tmp/systemctl /tmp/provision
    runuser -u deploy -- sh -c 'rm -rf /opt/corten-site/releases/*'
    printf '%s\n' $1 > /tmp/names
    mkdir -p "$handed/abc1234-1-1"
    for binary in $2; do
        printf '#!/bin/sh\n' > "$handed/abc1234-1-1/$binary"
        chmod 755 "$handed/abc1234-1-1/$binary"
    done
}
# provision_given <its argument> <the names expected there, in any order>
provision_given() {
    [ "$(sed -n "${1}p" /tmp/provision | listed)" = "$(echo "$2" | listed)" ]
}
asked() { grep -qx "$1" /tmp/systemctl; }
asked_only() { [ "$(grep -c . /tmp/systemctl)" = "$1" ]; }
take() { (take_over) > /dev/null 2>&1; }

# The old machine served no example; this one is given two. The certificate is the old one's,
# so provision.sh is given its names alone, and certbot is not run before the address is here.
# The release from before the examples has no binary for them: none is started, and the deploy
# after starts them.
redirects=www.site.test
examples='watchlist.site.test card-market.site.test'
handed_over 'site.test www.site.test' corten-site
is "a take-over with examples added ends well" take
is "  provision.sh is given the names that redirect on the certificate" provision_given 5 www.site.test
is "  and no example, as the certificate holds none" provision_given 6 ''
is "  the site is restarted on the release handed over" asked 'restart corten-site.service'
is "  and nothing else" asked_only 1
is "  the release is the one served" test -x /opt/corten-site/current/corten-site
is "  and the names given are not yet the ones held, so they are taken on after the address moves" fails given_are_held

# This one is also given them, and is handed a release that has their binaries.
handed_over 'site.test www.site.test' 'corten-site watchlist card-market'
is "a take-over with examples added and their binaries in the release ends well" take
is "  and starts none that provision.sh did not set up" asked_only 1

# The old machine served two; this one is given one of them. Both are set up as the old
# machine had them, the certificate being the same, and the one not given is taken off after
# the address moves.
examples=watchlist.site.test
handed_over 'site.test www.site.test watchlist.site.test card-market.site.test' 'corten-site watchlist card-market'
is "a take-over with an example removed ends well" take
is "  provision.sh is given the names that redirect alone as such" provision_given 5 www.site.test
is "  and every example on the certificate, the one removed among them" provision_given 6 'watchlist.site.test card-market.site.test'
is "  the site is restarted" asked 'restart corten-site.service'
is "  and each example set up whose binary is in the release" asked 'restart corten-watchlist.service'
is "    the one removed too, until the names given are taken on" asked 'restart corten-card-market.service'
is "  and nothing else" asked_only 3
is "  and the names given are not the ones held" fails given_are_held

# An example set up on a release from before the examples is left for the next deploy.
handed_over 'site.test www.site.test watchlist.site.test card-market.site.test' corten-site
is "a take-over of examples whose binaries the release lacks ends well" take
is "  and restarts the site alone" asked_only 1

# The names given are the ones held: nothing is taken on after the address moves.
examples='card-market.site.test watchlist.site.test'
is "the same names given in another order are the ones held" given_are_held
redirects=''
is "  and without one that redirects they are not" fails given_are_held

# A handed directory with no release in it is refused, and nothing is restarted.
handed_over 'site.test' ''
rmdir "$handed/abc1234-1-1"
is "a take-over with no release in what was handed fails" fails take
is "  and restarts nothing" fails test -e /tmp/systemctl

[ "$failed" = 0 ] || exit 1
echo "a new machine takes over with the old one's names, and starts what its release has"
