# <a id="choice-compiled-static-files"></a>**Static files are compiled into the program, a constant per file.**

[Back to the design index](../design.md#choices)

`embed!(pub struct
Static = "static")` includes the directory when the crate compiles, so the binary is the
whole deploy (no directory beside it to find or keep in step), and a page names a file by its
constant, `req.asset(Static::STYLE_CSS)`: a typo or a removed file does not compile. A name
that comes from data (an uploaded picture's) is `req.find_asset(name)`, an `Option`. The
cost is that a file added with no change to the code is seen at the next build that compiles
the crate, since a macro cannot ask cargo to watch a directory; `corten dev` reads the
directory where the macro read it, so it serves the new file at once and restarts without a
build when only those files changed (a removed file builds, so a page that names it does not
compile), and the release Dockerfiles touch every source before
building, so the crate compiles with every file. The PWA's icons, screenshots and worker
script are named by their constants too; an image another site serves is a `Uri`.

Stands on: bet (an app's static files are small enough to compile into its binary, a video
included: a short clip is, and long or many videos belong in storage of their own); platform (a
macro cannot ask cargo to watch a directory, so a new file waits for the next build that compiles
the crate); reasoned (the binary is the whole deploy, and a constant per file makes a removed
file a compile error).

Revisit when: an app's static directory makes builds or images measurably slower than files
beside the binary would, or startup measurably slower (every file is hashed when the app
starts, so a large video costs there too); or a macro on stable Rust can tell cargo to rebuild when a directory
changes (`proc_macro`'s path tracking is unstable today), which would end the wait for the next
build.

Last checked: 2026-11-06, rustc 1.99.1, where `proc_macro::tracked::path` is still unstable
(feature `proc_macro_tracked_path`) ([rust-lang/rust#99515 Tracking Issue for
proc_macro::{tracked_env, tracked_path}](https://github.com/rust-lang/rust/issues/99515) is
open).
