#!/usr/bin/env bash
# timer-perwait: each mutant of the queue's look, one at a time in a scratch worktree at the
# fixed commit, with the time tests run against it; the file is put back after each.
set -u
S=${S:?}; cd "$S/wt-m"; F=crates/corten/src/time.rs; out=$S/mut-out; mkdir -p "$out"; : >"$out/summary.txt"
run() { # <name> <sed expression>
    cp "$F" "$S/time.rs.orig"
    sed -i "$2" "$F"
    git diff -U0 -- "$F" | grep '^[+-] ' >"$out/$1.diff"
    [ -s "$out/$1.diff" ] || { echo "$1: the mutation changed nothing" >>"$out/summary.txt"; cp "$S/time.rs.orig" "$F"; return; }
    cargo test -p corten-run --all-features --lib -- tests::time:: >"$out/$1.log" 2>&1
    echo "== $1: exit $?; $(grep -E '^test result' "$out/$1.log" | head -1)" >>"$out/summary.txt"
    sed 's/^/   /' "$out/$1.diff" >>"$out/summary.txt"
    grep -E '^test tests::time::.* FAILED' "$out/$1.log" | sed 's/^/   /' >>"$out/summary.txt"
    cp "$S/time.rs.orig" "$F"
    [ -z "$(git status --short)" ] || echo "$1: the worktree is not clean after putting the file back" >>"$out/summary.txt"
}
run step-one-look-late '1356s/step <= past/step < past/'
run wait-one-look-late '1389s/at <= now/at < now/'
run look-one-step-late '1355s/now \/ STEP_NS;/(now \/ STEP_NS).saturating_sub(1);/'
run horizon-one-step-far '1196s/>= NEAR as u64/> NEAR as u64/'
rm -f "$S/time.rs.orig"
echo MUTDONE >>"$out/summary.txt"