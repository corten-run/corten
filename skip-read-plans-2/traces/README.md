# The rises' line tables and the planned text windows

Callgrind (one window of 1,000 requests, the counted kit's build of each side with debug line
tables) of the base `2f2f139a92` and the first head `15fcbd4162`, from which the pull request's
"where the rises come from" was read. Kept because the review asked for them; the readings at the
later heads are the counted kit's.

- `lines/<case>.h1-mapped.txt`: `crates/corten/src/h1.rs`'s instructions a request by line, each base
  line mapped to its head line by a diff of the two files, largest changes first (`new` marks a head
  line with no base line).
- `lines/<case>.other-files.txt`: every other file's change, by file and then by line.
- `callgrind/lines-<side>/<case>/`: the raw callgrind files those tables are read from
  (`callgrind.2-01` is the counted window); `<case>.count` is the window's count. Every file under `callgrind/` is gzipped.
- `callgrind/window-<side>/`: the `text-planned` and `text-planned-reset` windows (a profiling-only
  case: the `text-planned` GET once a connection, then a client reset) on the kit's own builds, with
  their counts (`text-planned-reset`: 19,114 on the base, 18,924 on the head).

Cases: `stalled-offer-own`, `post-chunked-extensions-own`, `abandoned-upload-cap-own` and `text-planned`.