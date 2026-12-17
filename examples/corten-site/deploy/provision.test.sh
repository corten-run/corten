#!/bin/sh
# What provision.sh does in the deploy user's directories, run as root in a container by the
# Site machine workflow's check and never on a machine: it makes a user and writes under /etc,
# /home and /opt.
#   docker run --rm -v "$PWD/examples/corten-site/deploy:/deploy:ro" ubuntu:26.04 sh /deploy/provision.test.sh
# Those lines run again whenever the script does, and the deploy key is on the machine by
# then: root must write nothing through a link that user put there. Only those lines are run
# here, cut out of the script from where it makes the user to the comment after them: the
# rest installs packages and asks Let's Encrypt.
set -eu

[ -e /.dockerenv ] || { echo "run this in a container: it makes a user and writes under /etc, /home and /opt" >&2; exit 1; }
here=$(cd "$(dirname "$0")" && pwd)
sed -n '/^id deploy /,/^# The deploy restarts the services/p' "$here/provision.sh" > /tmp/lines
echo "ssh-ed25519 AAAA a deploy key" > /tmp/deploy.pub
provision() { key=/tmp/deploy.pub sh -eu /tmp/lines; }

failed=0
# is <what is expected> <a command that succeeds when it is so>
is() {
    what=$1
    shift
    if "$@" > /dev/null 2>&1; then echo "ok    $what"; else echo "FAILS $what"; failed=1; fi
}
fails() { ! "$@"; }
owned() { [ "$(stat -c '%U %a' "$2")" = "$1" ]; }
as_deploy() { runuser -u deploy -- sh -c "$1"; }
# What root owns and the deploy user points a link at.
install -d /etc/victim.d
echo "root's" > /etc/victim
chmod 600 /etc/victim
untouched() {
    owned "root 600" /etc/victim && [ "$(cat /etc/victim)" = "root's" ] &&
        owned "root 755" /etc/victim.d && [ -z "$(ls -A /etc/victim.d)" ]
}
# stops_for <what was given as the key's file>
stops_for() {
    sh "$here/provision.sh" site.test someone@site.test "$1" 2> /tmp/said && return 1
    grep -q "not a file with a key in it" /tmp/said
}
# The rest of the script, without its comments: a line there that named one of that user's
# directories would be root's, and is not run here.
elsewhere() {
    sed '/^id deploy /,/^# The deploy restarts the services/d' "$here/provision.sh" |
        grep -v '^ *#' | grep -q '/home/deploy\|/opt/corten-site'
}

is "the lines that make the deploy user are found in provision.sh" grep -q useradd /tmp/lines
is "  and no line outside them names a directory of that user's" fails elsewhere
for service in watchlist card-market seller-desk deck-builder ui-gallery auction-room; do
    is "provision installs the $service service" grep -q "corten-$service.service" "$here/provision.sh"
    is "the $service service file is present" test -s "$here/corten-$service.service"
done
is "the reset instance service is present" test -s "$here/corten-example-reset@.service"
is "the examples' slice is present" test -s "$here/examples.slice"
# top_level <unit>: the slice it names has no dash, so systemd puts it directly under the root
# slice, beside system.slice where the site runs, and its CPUWeight is weighed against that one's.
top_level() {
    slice=$(sed -n 's/^Slice=//p' "$1")
    case $slice in
    "" | *-*) return 1 ;;
    esac
}
for service in watchlist card-market seller-desk deck-builder ui-gallery auction-room; do
    is "  the $service service runs in it" grep -qx "Slice=examples.slice" "$here/corten-$service.service"
    is "  which sits beside the site's system slice, not inside another" top_level "$here/corten-$service.service"
    is "  and is not started from a release without its binary" grep -qx "ConditionFileIsExecutable=/opt/corten-site/current/$service" "$here/corten-$service.service"
    is "  its reset timer is one that enabling starts" grep -qx "WantedBy=timers.target" "$here/corten-$service-reset.timer"
    is "  and restarts it" grep -qx "Unit=corten-example-reset@$service.service" "$here/corten-$service-reset.timer"
done
is "the auction room is reset every hour, as its lots close within half an hour" grep -qx "OnCalendar=hourly" "$here/corten-auction-room-reset.timer"
for service in watchlist card-market seller-desk deck-builder ui-gallery; do
    is "the $service is reset at 04:00 UTC, whatever the machine's time zone" grep -qxF "OnCalendar=*-*-* 04:00:00 UTC" "$here/corten-$service-reset.timer"
done
rejects_example() {
    sh "$here/provision.sh" site.test someone@site.test /tmp/deploy.pub "" "" "watchlist.other.test" 2> /tmp/said && return 1
    grep -q "give each name" /tmp/said
}
is "provision refuses an example outside the site domain" rejects_example
is "a first run ends well" provision
is "  the key's directory the deploy user's alone" owned "deploy 700" /home/deploy/.ssh
is "  and the key's file" owned "deploy 600" /home/deploy/.ssh/authorized_keys
is "  which holds the key, restricted" [ "$(cat /home/deploy/.ssh/authorized_keys)" = "restrict ssh-ed25519 AAAA a deploy key" ]
is "  where releases go that user's" owned "deploy 755" /opt/corten-site
is "  and the releases' directory" owned "deploy 755" /opt/corten-site/releases
is "a second run ends well" provision
chmod 666 /home/deploy/.ssh/authorized_keys
is "a run over a key's file others could write ends well" provision
is "  the file the deploy user's alone again" owned "deploy 600" /home/deploy/.ssh/authorized_keys

as_deploy 'cd /home/deploy/.ssh && mv authorized_keys kept && ln -s /etc/victim authorized_keys'
is "a run over a key's file that is a link to a file of root's fails" fails provision
is "  and root's file is as it was" untouched
as_deploy 'cd /home/deploy/.ssh && rm authorized_keys && mv kept authorized_keys'
as_deploy 'cd /home/deploy && mv .ssh kept && ln -s /etc/victim.d .ssh'
is "a run over a key's directory that is a link to a directory of root's fails" fails provision
is "  and root's directory is as it was" untouched
as_deploy 'cd /home/deploy && rm .ssh && mv kept .ssh'
as_deploy 'cd /opt/corten-site && mv releases kept && ln -s /etc/victim.d releases'
is "a run over a releases' directory that is such a link ends well" provision
is "  and root's directory is as it was" untouched
as_deploy 'cd /opt/corten-site && rm releases && mv kept releases'
is "a run with all of it put back ends well" provision
rmdir /opt/corten-site/releases
is "a run under umask 077 that makes the releases' directory ends well" sh -c 'umask 077 && key=/tmp/deploy.pub sh -eu /tmp/lines'
is "  and the directory is still one the service can read" owned "deploy 755" /opt/corten-site/releases
: > /tmp/empty
is "provision.sh stops before it installs anything for a key's file that is not there" stops_for /tmp/not-there
is "  for one that is empty" stops_for /tmp/empty
echo > /tmp/empty
is "  for one that holds an empty line" stops_for /tmp/empty
is "  and for a directory" stops_for /tmp

# The examples' first lines, from the slice they run in to the site's environment file, with a
# systemctl that says what it was asked.
sed -n '/^install -m 644 ".here\/examples.slice"/,/^cat > \/etc\/corten-site.env/p' "$here/provision.sh" |
    sed '$d' > /tmp/examples
mkdir -p /tmp/bin /etc/systemd/system
cat > /tmp/bin/systemctl <<'EOF'
#!/bin/sh
echo "$*" >> /tmp/systemctl
EOF
chmod 755 /tmp/bin/systemctl
# set_up <the example names given>
set_up() { rm -f /tmp/systemctl; PATH=/tmp/bin:$PATH here=$here domain=site.test examples=$1 sh -eu /tmp/examples; }
asked() { grep -qx "$1" /tmp/systemctl; }
env_is() { [ "$(cat "/etc/corten-$1.env")" = "$(printf '%s\n' HOST=127.0.0.1 "PORT=$2" "HOSTS=$1.site.test" PROXIES=127.0.0.1 ${3:+"$3"})" ]; }

is "the examples' lines are found in provision.sh" grep -q examples.slice /tmp/examples
is "  and end before the site's environment file" fails grep -q corten-site.env /tmp/examples
is "two examples given" set_up 'watchlist.site.test card-market.site.test'
is "  the units are installed" test -s /etc/systemd/system/examples.slice
is "    each example's" test -s /etc/systemd/system/corten-auction-room-reset.timer
is "  no example given has an environment file yet, before nginx sends its name on" fails test -e /etc/corten-watchlist.env
is "  nor is started" fails asked 'restart corten-watchlist.service'
is "  one not given is stopped, with its timer" asked 'disable --now corten-seller-desk.service corten-seller-desk-reset.timer'
is "  and has no environment file" fails test -e /etc/corten-seller-desk.env
echo HOSTS=watchlist.site.test > /etc/corten-watchlist.env
echo HOSTS=card-market.site.test > /etc/corten-card-market.env
is "one example removed of two served" set_up 'card-market.site.test'
is "  is stopped, with its timer" asked 'disable --now corten-watchlist.service corten-watchlist-reset.timer'
is "  and its environment file removed" fails test -e /etc/corten-watchlist.env
is "  the other keeps its own" test -e /etc/corten-card-market.env
is "none given" set_up ''
is "  leaves no environment file" fails test -e /etc/corten-card-market.env

# The rest of the script, from the certificate to the end, with stand-ins for certbot and nginx
# that say what they were asked in the same list as systemctl. An example given is set up only
# after nginx is reloaded with its name under a certificate that holds it: until then a deploy,
# which asks each example with an environment file whether it is ready (release.sh `examples`),
# would reach its name at the site's server and certificate, and be put back.
sed -n '/^certificate=/,/^echo "Ready/p' "$here/provision.sh" > /tmp/end
cat > /tmp/bin/certbot <<'EOF'
#!/bin/sh
echo "certbot $*" >> /tmp/systemctl
[ ! -e /tmp/refused ]
EOF
cat > /tmp/bin/nginx <<'EOF'
#!/bin/sh
echo "nginx $*" >> /tmp/systemctl
EOF
chmod 755 /tmp/bin/certbot /tmp/bin/nginx
mkdir -p /etc/nginx/sites-available /etc/nginx/sites-enabled
# finish <the example names given>
finish() {
    rm -f /tmp/systemctl
    PATH=/tmp/bin:$PATH here=$here domain=site.test email=someone@site.test redirects='' examples=$1 sh -eu /tmp/end
}
# first <the start of what was asked> <the start of what was asked after it>
first() {
    one=$(grep -n "^$1" /tmp/systemctl | head -n 1 | cut -d: -f1)
    two=$(grep -n "^$2" /tmp/systemctl | head -n 1 | cut -d: -f1)
    [ -n "$one" ] && [ -n "$two" ] && [ "$one" -lt "$two" ]
}

is "the lines from the certificate to the end are found in provision.sh" grep -q 'certbot certonly' /tmp/end
is "  and set the examples up" grep -q 'HOSTS=' /tmp/end
echo HOSTS=card-market.site.test > /etc/corten-card-market.env
touch /tmp/refused
is "a run whose certificate is refused, adding an example to one served, fails" fails finish 'card-market.site.test watchlist.site.test'
is "  certbot was asked for the names" grep -q '^certbot certonly' /tmp/systemctl
is "  the example added has no environment file, so no deploy asks for it" fails test -e /etc/corten-watchlist.env
is "  and is not started" fails asked 'restart corten-watchlist.service'
is "  the one served keeps its own" test -e /etc/corten-card-market.env
rm -f /tmp/refused
is "the same run with the certificate given ends well" finish 'card-market.site.test watchlist.site.test'
is "  the watchlist reads its port and its name" env_is watchlist 3101
is "  the card market those, and that it is served over HTTPS" env_is card-market 3102 HTTPS=1
is "  an example not given has no environment file" fails test -e /etc/corten-seller-desk.env
is "  each given is enabled" asked 'enable corten-card-market.service'
is "    with its reset timer started" asked 'enable --now corten-card-market-reset.timer'
is "  and started, which its unit skips where the release has no binary for it" asked 'restart corten-watchlist.service'
is "    the other too" asked 'restart corten-card-market.service'
is "  the certificate is asked for first, with its name" first 'certbot certonly .* -d watchlist.site.test ' 'restart corten-watchlist.service'
is "  then nginx reloaded with its name" first 'reload nginx' 'restart corten-watchlist.service'
is "    and enabled after that" first 'reload nginx' 'enable corten-watchlist.service'
is "  and nginx was given its route" grep -qF 'watchlist.site.test 127.0.0.1:3101;' /etc/nginx/sites-available/corten-site

[ "$failed" = 0 ] || exit 1
echo "provision.sh writes in the deploy user's directories as that user, and sets up the examples given once nginx serves their names"
