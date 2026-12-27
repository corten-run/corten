#!/usr/bin/env bash
# Builds the HttpArena entries, Corten 0.7.1 in the same entry, and gcannon. Runs on the droplet.
set -Eeuo pipefail
ROOT=/opt/i1447; cd "$ROOT"
export DEBIAN_FRONTEND=noninteractive
cloud-init status --wait || true
apt-get -o Acquire::Retries=5 update -qq
apt-get install -y -qq docker.io docker-buildx git make gcc libssl-dev liburing-dev python3 curl time
systemctl enable --now docker
ARENA=3ac680ccf916007f59b6ac64cdb870aef9d76641
GCANNON=a7ab6f907f87688652931cf04a0e2d9cf79e8a4a
git clone --quiet --filter=blob:none --no-checkout https://github.com/http-arena/HttpArena.git arena
git -C arena sparse-checkout set data certs requests frameworks/axum frameworks/ntex frameworks/proa frameworks/drogon frameworks/gin frameworks/aspnet-minimal frameworks/express frameworks/fastapi frameworks/spring-boot
git -C arena checkout --quiet "$ARENA"
git clone --quiet https://github.com/MDA2AV/gcannon.git gcannon
git -C gcannon checkout --quiet "$GCANNON"
make -C gcannon -j8 > build-gcannon.log 2>&1
mkdir -p out
build() { # name, command...
  local n=$1; shift
  local s=$(date +%s)
  if "$@" > "build-$n.log" 2>&1; then echo "built $n in $(( $(date +%s) - s ))s"; else echo "FAILED $n"; tail -15 "build-$n.log"; fi
}
build corten docker build -t i1447-corten corten
for n in axum ntex proa drogon gin express fastapi spring-boot; do build $n docker build -t "i1447-$n" "arena/frameworks/$n"; done
build aspnet-minimal docker build -t i1447-aspnet-minimal -f arena/frameworks/aspnet-minimal/Dockerfile arena
{
  echo "arena $ARENA"; echo "gcannon $GCANNON"; uname -a; nproc; lscpu; docker version --format '{{.Server.Version}}'
  docker image ls --no-trunc --format '{{.Repository}} {{.ID}}' | grep i1447
} > out/host.txt
sysctl -w net.core.somaxconn=65535 net.ipv4.tcp_max_syn_backlog=65535 net.ipv4.ip_local_port_range='1024 65535' net.ipv4.tcp_tw_reuse=1 net.ipv4.ip_local_reserved_ports='8080,8081,8082,8443' >> out/host.txt
echo done > setup.done