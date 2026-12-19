#!/bin/sh
# timer-perwait: diff the answers the two builds of the counted run gave, case by case.
cd "${S:?}/rc-builds" || exit 1
mkdir -p "$S/rc-answers"
n=0
for f in base/answers/*; do
  b=$(basename "$f")
  if ! cmp -s "$f" "head/answers/$b"; then
    n=$((n + 1))
    diff -a "$f" "head/answers/$b" >"$S/rc-answers/$b.diff"
    printf '%s: %s differing lines; ' "$b" "$(grep -c '^[<>]' "$S/rc-answers/$b.diff")"
    grep -a '^[<>]' "$S/rc-answers/$b.diff" | grep -ac 'corten-shell' | tr '\n' ' '
    echo "of them name corten-shell; sizes $(stat -c %s "$f") and $(stat -c %s "head/answers/$b")"
  fi
done
echo "differing answers: $n of $(ls base/answers | wc -l)"