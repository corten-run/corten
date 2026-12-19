#!/bin/sh
# timer-perwait: the rest of the byte-identity evidence, run in the build box after sections.sh.
set -eu
O=/rc/idn2-out; B=/root/work/delaytwo/bin
{
    echo "== symbol tables, placed head (kit-base) against the head with the second round's clock changes (kit-head)"
    for f in kit-base kit-head; do readelf -sW "$O/bin/$f" | awk 'NR > 3 { print $2, $3, $4, $5, $6, $7, $8 }' >"/tmp/sym-$f.txt"; echo "$f: $(wc -l <"/tmp/sym-$f.txt") symbols"; done
    echo "symbols whose line differs (value, size, type, binding, visibility, section, name): $(diff /tmp/sym-kit-base.txt /tmp/sym-kit-head.txt | grep -c '^<' || true)"
    for f in kit-base kit-head; do sed 's/\.llvm\.[0-9]*$//' "/tmp/sym-$f.txt" >"/tmp/symn-$f.txt"; done
    cmp -s /tmp/symn-kit-base.txt /tmp/symn-kit-head.txt && echo "with each name's .llvm.<number> ending taken off: the two tables are the same" || echo "with each name's .llvm.<number> ending taken off: THE TABLES STILL DIFFER"
    echo "the endings in each: $(grep -o '\.llvm\.[0-9]*$' /tmp/sym-kit-base.txt | sort | uniq -c | sort -rn | head -40 | awk '{print $2 "x" $1}' | tr '\n' ' ')"
    echo "                     $(grep -o '\.llvm\.[0-9]*$' /tmp/sym-kit-head.txt | sort | uniq -c | sort -rn | head -40 | awk '{print $2 "x" $1}' | tr '\n' ' ')"
    echo "== the dry run's placements, the placed head's (base-p<pad>) against the fixed head's (head-p<pad>), same pad and link seed"
    cat "$B/link-orders.txt" 2>/dev/null | tr '\n' ';'; echo
    for h in "$B"/head-p*; do
        n=${h##*-p}
        sh /rc/sections.sh "$B/base-p$n" "$h" >"/tmp/pl-$n.txt"
        echo "pad $n: $(grep '^sections the same' "/tmp/pl-$n.txt"); $(grep '^program headers' "/tmp/pl-$n.txt"); .text $(grep '^same *\.text ' "/tmp/pl-$n.txt" | awk '{print $3, $4}'); stripped $(grep '^without' "/tmp/pl-$n.txt" | awk '{print $8}' | uniq | tr '\n' ' ')"
    done
} >"$O/identity-more.txt" 2>&1
chmod a+rw "$O/identity-more.txt"