#!/usr/bin/env bash
set -euo pipefail

# Runner-local only. Neither native runner receives different build arguments.
recipe=bench/fullstack/apps/leptos/Dockerfile
context=${recipe%/*}
buildkit=moby/buildkit@sha256:806a47f64ca083ba5729962932a9a5221cce2caf09948e20e671161835091f0c # v0.35.2
platform=linux/amd64

key() {
  test "$(uname -m)" = x86_64
  { printf '%s\n' "$buildkit" "$platform"; sha256sum "$recipe"; } | sha256sum | cut -d ' ' -f 1
}

verify_blob() {
  local file="$cache/blobs/sha256/${1#sha256:}" actual
  if [[ ! -f "$file" || -L "$file" || $(stat -c %s -- "$file") != "$2" ]]; then
    echo 'Refusing Catalog tools cache: missing cache blob or incorrect size.' >&2
    return 1
  fi
  actual=$(sha256sum -- "$file")
  if [[ "${actual%% *}" != "${1#sha256:}" ]]; then
    echo 'Refusing Catalog tools cache: cache blob digest does not match its descriptor.' >&2
    return 1
  fi
  printf '%s\n' "$file"
}

case ${1:-} in
  key) key ;;
  create)
    builder=${2:?}
    docker buildx create --name "$builder" --driver docker-container \
      --driver-opt "image=$buildkit" --driver-opt default-load=true
    docker buildx inspect --bootstrap "$builder"
    ;;
  verify)
    download=${2:?}
    expected=${3:?}
    cache=${4:?}
    [[ "$expected" =~ ^[a-f0-9]{64}$ ]]
    shopt -s nullglob dotglob
    archives=("$download"/*)
    if (( ${#archives[@]} != 1 )) || [[ ! -f "${archives[0]}" || -L "${archives[0]}" ]]; then
      echo 'Refusing Catalog tools cache: expected one archive.' >&2
      exit 1
    fi
    actual=$(sha256sum -- "${archives[0]}")
    if [[ "${actual%% *}" != "$expected" ]]; then
      echo 'Refusing Catalog tools cache: archive digest does not match the verified main run.' >&2
      exit 1
    fi
    mkdir -- "$cache"
    unzip -q "${archives[0]}" -d "$cache"
    for path in oci-layout index.json blobs blobs/sha256; do
      test ! -L "$cache/$path"
    done
    jq -e '.imageLayoutVersion == "1.0.0"' "$cache/oci-layout" >/dev/null
    describe='def descriptors: if type == "array" and length > 0 and all(.[];
      (.digest | type == "string" and length == 71 and test("^sha256:[a-f0-9]{64}$")) and
      (.size | type == "number" and . > 0 and . < 9007199254740992 and floor == .)) then
        unique_by([.digest, .size])[] | [.digest, .size] | @tsv
      else error("invalid cache blob descriptor") end;'
    manifests=$(jq -ber "$describe"' if .schemaVersion == 2 then .manifests | descriptors
      else error("invalid cache index") end' "$cache/index.json")
    while IFS=$'\t' read -r digest size; do
      file=$(verify_blob "$digest" "$size")
      blobs=$(jq -ber "$describe"' if .schemaVersion == 2 and (.layers | type == "array" and length > 0) then
        [.config, .layers[]] | descriptors else error("invalid cache manifest") end' "$file")
      while IFS=$'\t' read -r digest size; do
        verify_blob "$digest" "$size" >/dev/null
      done <<< "$blobs"
    done <<< "$manifests"
    ;;
  seed)
    builder=${2:?}
    cache=${3:?}
    trace=${4:?}
    if timeout --kill-after=5s 90s docker buildx build --builder "$builder" --platform "$platform" --progress rawjson \
      --file "$recipe" --target tools --cache-from "type=local,src=$cache" \
      --output type=cacheonly "$context" > "$trace" 2>&1; then
      result=$(jq -Rrs '
        [split("\n")[] | fromjson? | .vertexes[]? |
          select(.completed and (.error | not) and ((.inputs // []) | length > 0) and
            (.name | type == "string" and test("^\\[tools [0-9]+/[0-9]+\\] RUN .*cargo install cargo-leptos "))) |
          (.cached // false)] | unique |
          if . == [true] then "hit" elif . == [false] then "miss" else "unobserved" end
      ' "$trace") || result=unobserved
      printf 'Leptos cargo-leptos cache: %s\n' "$result" >&2
      printf '%s\n' "$result"
    else
      status=$?
      printf 'Leptos cache seed unavailable (exit %s); use the normal build.\n' "$status" >&2
      exit "$status"
    fi
    ;;
  export)
    builder=${2:?}
    cache=${3:?}
    mkdir -- "$cache"
    docker buildx build --builder "$builder" --platform "$platform" --progress plain \
      --file "$recipe" --target tools --cache-to "type=local,dest=$cache,mode=max" \
      --output type=cacheonly "$context"
    du -sb -- "$cache"
    ;;
  remove)
    builder=${2:?}
    if ! builders=$(docker buildx ls --format '{{.Name}}'); then
      echo 'Could not confirm whether the private Leptos builder remains.' >&2
      exit 1
    fi
    if grep -Fxq -- "$builder" <<< "$builders"; then
      docker buildx rm "$builder"
    fi
    ;;
  *) exit 2 ;;
esac
