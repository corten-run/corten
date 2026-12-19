# The placed code after the third review

[#3462 Look before a handler on a plain socket without leaving the waker](https://github.com/corten-run/corten/pull/3462)
changed comments, a test, `docs/design.md` and a debug-only assertion after plan 3's head
`0f1e80de64`, in `eb6744ec54`. This shows the release probe's machine code is the code plan 3 read.

The placement kit's build of plan 3's probe (release, thin LTO, one codegen unit), in a fresh Debian
13 container at the run hosts' paths (`/root/corten`, `/root/work/unstaged`, the plan under
`/root/corten/skip-read-plans-3/skip-read-3`), from the kit at `5ff590ad49`: `ident.sh` runs
`DRYRUN=1 plan.mjs` and `build.sh` of `plans/pair/plan.json`, plan 3's plan with `eb6744ec54` as
the base and `0f1e80de64` as the head, so that plan 3's head builds where the runs built it.
`sections.sh` (from `evidence/timer-perwait-fix`) compares the two unpadded binaries.
`sections.txt` is its output; `out/` holds the build's record.

1. Plan 3's head came out as both runs recorded it: `091be5fffe9d...`, 5,547,136 bytes.
2. `eb6744ec54`: `4c59b39bc29d...`, 5,547,456 bytes. The files differ.
3. `.text`, 3,004,118 bytes: the same bytes in both (`41f9978fe109...`). 29 of 34 sections are the
   same, `.text`, `.eh_frame` and `.gcc_except_table` among them, and so are the program headers.
4. The five that differ: `.symtab`, `.strtab` (the static symbol table, not loaded) and
   `.note.gnu.build-id` (a hash of the file), and two of the same size in each: `.data.rel.ro`, 21
   four-byte words, each a line number in `h1.rs` moved by 10 (old 1,302 to 1,412) or by 16 (old
   1,712 to 3,137), as the lines added above them move them; and `.rodata`, two bytes of one
   string, a tracing callsite's name `.../h1.rs:2469` that reads `2485`.
5. Without the symbol table and the build-id note the files are 4,667,112 bytes each, and the
   sections that still differ are those two: `f457313cf986...` and `5096f60663d3...`.

So the machine code plan 3 read is the code of `eb6744ec54`; what differs is the line numbers the
code reports in panics and traces.
