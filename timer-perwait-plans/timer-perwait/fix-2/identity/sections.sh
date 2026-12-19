#!/bin/sh
# timer-perwait: what differs between two builds of the plan's probe, section by section.
#   sections.sh <binary a> <binary b>
# Prints each file's SHA-256 and size; every section's size and SHA-256 in both (its bytes read
# from the file at the offset and size readelf gives), marking the ones that differ; whether the
# program headers are the same; and each file's SHA-256 once its symbol table and its build-id
# note are taken out (objcopy --strip-all --remove-section=.note.gnu.build-id).
set -eu
a=$1; b=$2; t=$(mktemp -d)
for f in "$a" "$b"; do echo "file $(basename "$f") $(sha256sum "$f" | cut -d' ' -f1) $(stat -c %s "$f") bytes"; done
# name, type, offset and size (hex) of each section but the first, empty one
table() { readelf -SW "$1" | sed -n 's/^ *\[ *[0-9]*\] \(\.[^ ]*\) *\([A-Z_0-9]*\) *[0-9a-f]* \([0-9a-f]*\) \([0-9a-f]*\) .*/\1 \2 \3 \4/p'; }
table "$a" >"$t/ta"; table "$b" >"$t/tb"
[ "$(cut -d' ' -f1 "$t/ta")" = "$(cut -d' ' -f1 "$t/tb")" ] && echo "sections: the same $(wc -l <"$t/ta") names in the same order" || echo "sections: DIFFERENT NAMES"
sum() { # <file> <type> <offset> <size>
    if [ "$2" = NOBITS ]; then echo "(no bytes in the file)"; else dd if="$1" iflag=skip_bytes,count_bytes skip=$((0x$3)) count=$((0x$4)) status=none | sha256sum | cut -c1-64; fi
}
same=0; differ=
while read -r s ty off size; do
    lb=$(grep "^$s " "$t/tb"); offb=$(echo "$lb" | cut -d' ' -f3); sizeb=$(echo "$lb" | cut -d' ' -f4)
    sa=$(sum "$a" "$ty" "$off" "$size"); sb=$(sum "$b" "$ty" "$offb" "$sizeb")
    if [ "$sa" = "$sb" ] && [ "$size" = "$sizeb" ]; then same=$((same + 1)); echo "same    $s $((0x$size)) $sa"; else differ="$differ $s"; echo "DIFFERS $s $((0x$size)) $sa | $((0x$sizeb)) $sb"; fi
done <"$t/ta"
echo "sections the same: $same; differing:${differ:- none}"
readelf -lW "$a" | sed -n '/Program Headers/,/Section to Segment/p' >"$t/pa"; readelf -lW "$b" | sed -n '/Program Headers/,/Section to Segment/p' >"$t/pb"
cmp -s "$t/pa" "$t/pb" && echo "program headers: the same" || { echo "program headers: DIFFER"; diff "$t/pa" "$t/pb" || true; }
for f in "$a" "$b"; do
    objcopy --strip-all --remove-section=.note.gnu.build-id "$f" "$t/s"
    echo "without symbol table and build-id note: $(basename "$f") $(sha256sum "$t/s" | cut -d' ' -f1) $(stat -c %s "$t/s") bytes"
done
rm -rf "$t"