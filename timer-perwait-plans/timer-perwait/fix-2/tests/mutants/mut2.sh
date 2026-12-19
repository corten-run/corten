#!/usr/bin/env bash
# timer-perwait, second round: three mutants, one at a time in a scratch worktree at the
# code commit, with the time tests run against each and timed; the file is put back after each.
set -u
S=${S:?}; cd "$S/wt-m"; F=crates/corten/src/time.rs; out=$S/mut2-out; mkdir -p "$out"; : >"$out/summary.txt"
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
# The heap's waits never come near: the reviewer's mutant, which hung the paused-clock test.
run heap-never-moved '1376s/- self.cursor >= NEAR as u64 {/- self.cursor >= 0 {/'
# The second round's three clock reads, back on Tokio's clock, one at a time.
run interval-on-tokios-clock '130s/interval_at(now(), period)/interval_at(Instant::now(), period)/'
run reset-on-tokios-clock '208s/self.reset_at(now());/self.reset_at(Instant::now());/'
run elapsed-on-tokios-clock '293s/=> now() >= \*deadline,/=> Instant::now() >= *deadline,/'
rm -f "$S/time.rs.orig"
echo MUTDONE >>"$out/summary.txt"