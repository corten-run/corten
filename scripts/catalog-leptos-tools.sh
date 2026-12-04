#!/usr/bin/env bash
set -euo pipefail

# Runner-local only. Neither native runner receives different build arguments.
recipe=bench/fullstack/apps/leptos/Dockerfile
context=${recipe%/*}
buildkit=moby/buildkit@sha256:c5f8862f52499773af85bc07695b2379ef08e8002352b0df2c4864c91d78dabe
platform=linux/amd64

key() {
  test "$(uname -m)" = x86_64
  { printf '%s\n' "$buildkit" "$platform"; sha256sum "$recipe"; } | sha256sum | cut -d ' ' -f 1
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
    jq -e '.schemaVersion == 2 and (.manifests | type == "array" and length > 0 and
      all(.[]; .digest | type == "string" and test("^sha256:[a-f0-9]{64}$")))' "$cache/index.json" >/dev/null
    manifests=$(jq -ber '.manifests[].digest' "$cache/index.json")
    for manifest in $manifests; do
      file="$cache/blobs/sha256/${manifest#sha256:}"
      test -f "$file"
      test ! -L "$file"
      blobs=$(jq -ber 'if .schemaVersion == 2 and (.layers | type == "array" and length > 0) then
        [.config, .layers[]] | if all(.[]; .digest | type == "string" and test("^sha256:[a-f0-9]{64}$"))
        then .[].digest else error("invalid cache blob descriptor") end
        else error("invalid cache manifest") end' "$file")
      for blob in $blobs; do
        file="$cache/blobs/sha256/${blob#sha256:}"
        test -f "$file"
        test -s "$file"
        test ! -L "$file"
      done
    done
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
  *) exit 2 ;;
esac
