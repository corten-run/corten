# <a id="choice-open-files"></a>**On Linux, serving raises the process's soft limit on open files to its hard one.**

[Back to the design index](../design.md#choices)

The soft limit is often 1,024 where the hard one is 524,288. An app started that way stops
accepting at about a thousand connections, under load and never at startup, and
`App::max_connections` cannot help
([#3743 serve keeps the soft open-file limit it was started with, so an app in a default container stops accepting at about 1,000 connections](https://github.com/corten-run/corten/issues/3743)).
The low soft limit protects programs that call `select`, which cannot use a file numbered above
1,023. Tokio waits with `epoll`, so Corten has no use for it. systemd asks a program that does
not call `select` to raise its own soft limit, and Node and Go do.

One call does it, in the start that an `App` and a `Server` without one share, before the first
accept and before per-core workers start: two system calls at startup, nothing for a request.
The limit is the whole process's, which a library should not change lightly. It does here
because Corten is what accepts the connections, for a `Server` as much as for an `App`, and an
app that moved from one to the other would otherwise meet the old stop again, under load.
The change only goes up, never past what the system already allows the process, and happens
only when the app serves, not when it links the crate. An app's tasks have been spawned by
then, so one may run for a moment under the old limit.

A refusal is one warning with both limits, and the app starts. Only where a sandbox denies the
system call itself (`prlimit64`) are they wrong. rustix's `getrlimit` has no error to return, so
there a release build warns with meaningless numbers and serves, and a debug build panics.

What it changes for others: a child process inherits the raised limit. That breaks one that
calls `select`, and slows one that closes every possible file as it starts: about 20 ms at a
limit of 524,288 and 51 s at 1,073,741,816, where 1,024 took 0.1 ms. Go puts the old one back
in the programs it starts. Rust's `std::process` can do that only through `pre_exec`, which is
`unsafe` ([Rule 11](../design.md#rule-no-unsafe)), so the guide gives the shell's `ulimit` instead. And the
soft limit no longer happens to stop an app at about a thousand connections. It was never a
bound for memory ([Choice 19](019-head-size.md)); `App::max_connections` is. An operator who
wants a lower limit sets the hard one, which Corten does not touch.

Not chosen: a setting on `App` or `Server` to leave the limit alone, since the hard limit
already is one and no app is known to need another; the raise for an `App` only, with lines in
the guide for a `Server`, since the need is the same; a line at startup when the hard limit is
low, since that is the operator's own setting, Corten cannot tell how many files the app needs,
and a failed accept already logs the error; macOS, since rustix would be a new dependency
there, Go has to read a second limit there (`kern.maxfilesperproc`), and apps are developed on
it more than served.

Stands on: measured (the watchlist's release build, started with a soft limit of 256 and a hard
one of 524,288, then 1,000 connections opened and held, a request on each, three runs of each
build: 246 answered before, all 1,000 after); platform (systemd's `systemd.exec` manual, on
`LimitNOFILE=`; Node's and Go's startup; Linux lets any process raise its soft limit as far as
its hard one, unless `fs.nr_open` has since been set below that; Docker's default seccomp
profile and systemd's `@default` call set allow `prlimit64`); bet (few apps start programs, or
link C libraries, that call `select` or close every possible file, and few sandboxes deny
`prlimit64`); value
(`corten::serve` is production-ready as it is, README Values 7).

Revisit when: Tokio or the standard library raises the limit itself; the standard library can
set a child's limits without `unsafe`; an app is found whose child or C library broke on the
raised limit, or that serves with Corten inside a process whose soft limit it has to keep; or
Corten is served in production on another Unix with a low soft limit.

Last checked: 2026-12-26, the figures above, before on `d639d3f344` and after on
`a04d8782a9`, and there `serving_raises_the_soft_open_file_limit` in
`crates/corten/src/tests/server.rs`; 2026-12-26, systemd 259's manual, Node 26.0.0's `src/node.cc`, Go 1.25.0's
`syscall/rlimit.go` and `syscall/exec_linux.go`, Linux 6.12's `do_prlimit` and rustix 1.1.7,
read; 2026-12-26, Docker's profile as `moby/profiles` had it, and systemd's set from 245 to 255,
beside rustix 1.1.7's use of `prlimit64`; 2026-12-26, in the review of `6a81f4133f`, a C
program that closes every file number up to its soft limit, one run at each limit.
