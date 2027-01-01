# <a id="choice-profile-build"></a>**A profile-guided release is an option of `corten build`, which runs the app while a command the app names sends it requests.**

[Back to the design index](../design.md#choices)

`corten build --profile-from
<command>` runs the toolchain's four steps: an instrumented build, that copy of the app at
work, `llvm-profdata merge`, and the release build with the merged profile
([deploying](../guide/deploy.md#a-profile-guided-build)). `corten build` alone is the build it
was. The command is the app's because what it sends decides the gain, and it does nothing
but send: `corten build` starts the copy on a free port it gives the command in `PORT`,
waits for it to listen, and stops it with `SIGTERM` when the command ends, so that the copy
writes its profile. The copy is started without `HOST`, so one that reads it listens on
this machine only, where the build and the command look for it; an app that binds
listeners of its own binds the addresses it chooses. An app that binds a port of its own
and never reads `PORT`, which `serve_on` and `serve_wrapped` let it be, never listens on a
port the build picked, so the build is told that port by an argument of the option's own,
`--port <port>` before `--profile-from`: the copy is looked for there, and it and the
command are given that port in `PORT`. A `PORT` in the build's own environment is not
read, with the argument or without, so a build that names no port picks its port as it
did. Three things changed with the argument for every profiled build, one that names no
port included: an app that did not listen is told where it was looked for and of `--port`;
a look whose connection met itself is no longer taken for the copy listening, which a
picked port, always in the range the system gives outgoing connections, could be; and the
copy's exit is read after each look of the wait, not before it, so a copy that exited
during a look is not taken for what accepted. A
named port that something already listens on is refused, before the first build and again
before the copy starts, since that listener would answer the wait and the command in the
copy's place; a port the build picks is one nothing listened on when it was picked.
The build has to release that port for the copy to bind it. If the copy exits during the
wait, another process may have taken it. Neither the exit status nor the app's own words
reliably identify a bind error, so the build tries once more on a different port, showing
both starts' output and taking the profile from the second start's directory alone. That
can repeat startup even for an unrelated error. A named port cannot be changed, and once
the command starts it is never repeated: its requests may have effects of their own. The
first look comes after the target directory's lock is taken, so a second build there that
names the port the first one's copy holds is told that a build is running, not to stop
what listens; a refusal at that look has built nothing and leaves the lock's file, in a
target directory it makes when there was none. The
wait is a connection to either loopback address at that one port, and an app's other
listeners are its command's to wait for. A connection does not say whose socket accepted
it: a copy that has exited by then is not taken for the listener, and a program that takes
the port between the build's last look and the copy's own bind is, a window that two more
looks at a named port narrow and that the build cannot close without knowing the copy's
sockets. The copy cannot bind the same address then, unless both sockets set
`SO_REUSEPORT`, as two instances of one app may: the system then shares the command's
connections between the two, and the look after the copy stops the build only if the
other is still listening, which is reasoned from the measured bind and was not run through
a build. A copy that
has exited by the time the command ends stops the build. One still running when the
command ends (still starting, or one that does not exit when it cannot bind) is stopped as
any copy is, whatever status it then leaves with, since an app
may exit non-zero on `SIGTERM` by design. So the build looks at a named port when the
command has ended and before it stops the copy, and stops when nothing accepts at either
loopback address there: a copy that listens on the port it was named would. That look
holds no guarantee of its own and is kept: the timing it catches was reproduced (a program
that answered the wait and left while the command ran, the copy still starting when the
command ended), its wrong stop needs a serving copy's queue to be full after the command
has ended, and what it does not see is stated below. The build looks once more after the
copy has exited, and stops when something listens there, which is not the copy.
What the two looks establish is that something accepted a connection on a loopback address
of the port when the command ended, and that nothing listens there once the copy has
exited. Neither shows that the copy is what answered the command, and no look can. Three
timings end with the build succeeding and its release built from a profile of a copy the
command never reached. In the first, another program takes the named port in that window,
answers the wait and the command and leaves while the command runs, and the copy, still
starting or trying its bind again, binds the port before the command ends. In the second,
a program on the other loopback address of the named port, beside a copy bound to its own,
answers a command that asks that address (as one that asks `localhost` may) and leaves
before the copy has exited, which needs no race with the copy's start. In the third,
another program takes the port in that window and answers the wait and the command, the
copy is still running when the command ends, and the program leaves between the look at
the command's end and the copy's exit. The first two were reproduced, and tests hold them
as what the build does, to change when the gap is closed; the third is reasoned. Each
look has a cost of its own, a build stopped whose profile was good: the one before the
copy is stopped, when the queue of connections a serving copy has not accepted is full at
that instant; the one after it, when a program begins to listen on the port once the copy
has left it (a supervisor starting the app again). And a listener on the other loopback
address of the named port, which a copy bound to its own address can serve beside for the
whole run, stops the build at whichever look finds it, the one after the copy included:
the build cannot tell that the command never reached it, and a command that asks
`localhost` may have, so it takes the cautious reading. Starting, waiting and stopping are where a script goes wrong without a
word (a copy killed, not waited for, or left running writes no profile or a stale one), so
they are in the command once and not in each app's script. The instrumented copy has a
target directory of its own, so `target/release` never holds a binary that writes a
profile, and a step that fails leaves the last release standing. What can be told is wrong
without building is refused before the first build: a toolchain without `llvm-profdata`, a
system that cannot ask the copy to stop, a command that is not there, a `--port` that is no
port number, is given without the option or names a port something listens on, another profiled
build in the same target directory, and a Cargo configuration that may set flags the profile's flag, which has to
go in the environment, would replace. A command that fails,
a copy that exits early on its last attempt or does not listen, a profile not written, and a package that
builds two binaries each stop the build after the copy and before the release.
Cargo arguments come from a closed list given before `--profile-from` (`--features`,
`--all-features`, `--no-default-features`, `--locked`, `--package`, `--bin`), passed in
the same order to both builds, so the profile is of the binary the release is, and a
misspelled one is refused rather than built past; an argument that moves the release from
Cargo's default `target/release` (`--target`, `--target-dir`, `--profile`) is refused, since
the copy has to run where it is built to be profiled. Cargo's configuration is not checked
for them: a target set there is Cargo's to apply, and the copy it builds has to run on the
machine that builds it.
The standard library the `corten` command is held to can kill a child but not ask it to
stop, so the command has the shell send `SIGTERM`, and the option is Unix only: Windows
has no command that sends another process a Ctrl-C.
Not chosen: the steps left to the guide, which each app then copies with their traps (the
profiles the build's own macros write, a profile left from an earlier run, the
configuration's flags dropped, the copy killed); a command that starts and stops the copy
itself, which moves the same traps into every app's script; the four steps written into the
starter's Dockerfile behind a build argument, which gives a build outside the image nothing
and has the traps over again in a Dockerfile (the image's build runs this command instead,
[Choice 69](069-profile-image.md)); a profile by default, since a build cannot know
an app's requests and the second build and the run are minutes; reading Cargo's
configuration as Cargo does to keep its flags, which takes a TOML parser the command does
not have; an `llvm-profdata` found on the `PATH`, which may read another LLVM's format;
and every argument after a `--` passed to Cargo, which lets one that moves the binary or
its messages through to steps that read both. For an app with a port of its own, not
chosen: the port read from the environment's `PORT`, the variable an app and `corten dev`
already read one from, which needs no argument and was built first. It changes the build
of every app that has `PORT` set and never asked: the app's usual port is refused while
`corten dev` or the app holds it, where a free one was picked before; the copy holds the
port the dev server binds at its next restart; two builds on one machine that share an
exported `PORT` meet on it; and a copy that a cancelled build left running refuses every
build after it. A build that works as it did comes before one way to name a port (README
Values, the order), and `corten dev` takes `--port <port>` already, the value after it.
The argument accepts all four of those costs for the app that names a port, and none for
any other: the port is refused while `corten dev` or the app holds it, the copy holds the
port the dev server binds at its next restart, two builds on one machine that name the
port meet on it, and a copy that a cancelled build left running holds the port, so that
each later build that names it is refused until the copy is stopped, by a refusal that
names such a copy among what may hold the port. Nor both, the argument and
the variable, which keeps each of those costs; `corten dev` made to read its `--port` as
this one is read, in the same change: the two commands read it differently then
(`--port=<n>` was build's alone, and `dev` passed its value on to the app unchecked, a `0`
included, which the app binds as a free port), and that was left for a change of its own,
since made: `dev` reads it with build's reader and refuses any other argument
([#2046 corten dev `--port=<n>` is passed over without a word and the app starts on 3000; corten build takes both spellings](https://github.com/corten-run/corten/issues/2046)); a copy's status after `SIGTERM` read as the
build's failure, which would stop the build in the third timing above when the copy that
could not bind exits with an error's status, and would refuse an app that exits non-zero on
`SIGTERM` by design with its profile written; an argument that skips the wait and leaves
it to the command, which puts a wait in every such app's script and has nothing look for
the copy before the command runs; finding the
sockets the copy listens on under `/proc`, which Linux alone has, and which says nothing of
which of several the command is for; sockets the build binds and hands the copy
(`LISTEN_FDS`), which the app would have to be written to take; and the guide saying an app
must listen on `PORT`, which refuses an app the library lets be written.

Stands on: measured (the catalog app built by the option took 30,730 fewer cycles a request
than its ordinary build on the catalog page at the median of 10 alternated rounds, 21% of
the ordinary build's 143,443, lower in all 10, and 32,516 fewer where it compressed each
answer, 14% of 230,402, lower in 8 of 10, from a command of 3,000 requests; ten earlier
rounds of each on a busier machine gave 29% and 18%; one profiled build from an empty
target directory took about eleven minutes against about four for one ordinary build;
what a command leaves out can cost more instructions a request than no profile, cycles
and time not measured: on card-market, by callgrind, a
profile whose command never asked for the item page made that page cost 4.1% more
instructions a request than the ordinary build, and 7.2% more in Brotli, and one whose
command never had an answer in Brotli made the two pages' Brotli answers cost 17.2% and
9.5% more, where what a command did ask for cost 3.9% to 26.7% fewer, each the median of
three counts, from each of two builds of each profile);
platform (rustc's `-Cprofile-generate` and `-Cprofile-use` and the `llvm-tools`
component's `llvm-profdata`; Cargo reads rustflags from the environment or from its
configuration and never both, and builds a crate again, one from the registry included,
when the file `-Cprofile-use` names is replaced; a process that returns from `main` or
calls `exit` writes its profile and one that a signal ends does not; a connection to a
port is accepted as soon as a socket listens there, whichever process holds it, while that
socket's queue of connections not yet accepted has room: a listener that accepts nothing
answers a look until the queue is full and reads as a free port after, 129 looks answered
and the 130th not, in each of two runs, by a standard-library listener on Linux 6.18; two
sockets listen on one port at the two loopback addresses, as a Corten app's own do, so a
copy bound to one serves beside another program's listener on the other; two sockets that
both set `SO_REUSEPORT` listen on one address and port and are each given some of its
connections, 20 and 20, 21 and 19, and 21 and 19 of 40 in three runs on Linux 6.18, where a
socket without the option is refused the address; Linux
gives an outgoing connection a port from a range, 32768 to 60999, so that a connection to
a port in the range that nothing listens on is, once in some tens of thousands, given that
port as its own and connects to itself); reasoned (a connection cannot tell the copy from
another listener on the port, so a named port is one nothing listens on before the copy
starts; a process that has exited holds no socket, so what accepts on the named port after
the copy has exited is not the copy, unless the copy left its listener to a child that
outlives it; a copy that listens on the named port accepts a connection there while its
queue has room, so a port nothing accepts on while the copy runs is one the copy does not
listen on, or one whose queue is full; what accepts on the port when the command has ended
need not be what accepted while it ran, and a look is answered at one loopback address where the
command may have asked the other, so neither later look shows that the copy answered the
command; a `PORT` in the environment is set for running the app, so a build that read it
would be changed, or refused, by a setting made for something else; a
separate target directory is the only place an instrumented build cannot be mistaken for
the release; a refusal before the first build costs nothing, where a dropped linker flag
or a missing tool found after it costs a build); bet (an app has, or will write, a command
that reaches the routes its readers do, in the codings they are answered in, which the
build cannot check (and a release it builds without a word from a command that left some
out is bet to be no slower than the ordinary one, where the counts above say it can take
more instructions on what was left out): a command that sent
the copy nothing leaves a profile of the app starting and stopping; and the app listens on
`PORT` as `corten dev` already asks of it, or binds a TCP port its author can name, on a
loopback address or on every address, where waiting for that one port is enough); value (fast and proven fast, with mistakes
failing early and one way to build a release, and the option kept off every app that does
not ask for it, README Values; by their order, a build that a setting made for something
else cannot change comes before one way to name a port).

Revisit when: an app needs the option whose only listener is not a TCP port (a Unix
socket), whose port is bound on no loopback address, or whose command cannot tell when its
other listeners are ready; a command's requests are found to have gone to another program
on the named port, and the build to have succeeded, by any of the three timings above (a
program that took the port as the copy started and left before the copy bound it, one on
the other loopback address that the command asked and that left before the copy had
exited, or one that left between the two later looks), or to have been shared with a
program that set `SO_REUSEPORT` beside the copy, or a build whose copy served is found stopped: by the look before the copy is
stopped with the copy's queue full, by the look after the copy for a listener that came
after it, or by that look for a listener on the other loopback address that the command
never reached; builds are found refused on a named port for a copy that a cancelled build left
running, which the build could stop itself only by catching the signal that ends it or by
keeping a record of the copy's process, neither of which the command has; an app's build is found to need the port from
its environment after all; Cargo can add a flag to the ones its configuration sets, or builds with a
profile itself, so the refusal or the steps go; the standard library can ask a child
process to stop, or an app on Windows needs the option; an app's release needs a Cargo
argument not on the list (a cross build, a custom profile); or an app measures a profile from its own command
gaining nothing over the ordinary build, or a release that is slower than the ordinary
build, in cycles or time, on what its command left out: the build would then have to say
what the copy was sent, or refuse a copy that was sent nothing.

Last checked: 2026-11-19, the rounds above at `b032155e2` (the earlier ones on the sources
of `70544a54a`) with rustc and Cargo 1.99.1 in `rust:1-bookworm`, the catalog app
(`bench/catalog/corten`) with its default features on one CPU under `wrk` with 64
connections; 2026-11-24, what a command leaves out, `examples/card-market` at `be1192a7b`
with rustc 1.100.0 in `rust:1-trixie` and callgrind 3.24.0 over one connection (tag
`evidence/profile-coverage`); 2026-11-19, Cargo 1.99.1: a build given `-Cprofile-use` compiled a registry
crate again after the file at the same path was replaced, an ordinary build after a
profiled one compiled nothing and put the binary without the profile back in
`target/release`, an empty `RUSTFLAGS` left the configuration's flags out, and a file
named by `include` had its `rustflags` read; 2026-11-19, rustc 1.99.1: an instrumented
server ended by `SIGTERM`'s default action left no profile file, and the same server
leaving through `exit` on that signal left one; 2026-11-20, the list of Cargo arguments
([#1731 corten build --profile-from passes no Cargo arguments, so an app whose release needs features, a package, a target or the lock cannot use it: decide what corten build passes on](https://github.com/corten-run/corten/issues/1731)),
a profiled build of a two-binary package given `--no-default-features --features=given -p
--locked --bin` and an empty `-F` on Cargo 1.100.0, selecting a workspace member that is not
the default one: each build was given exactly them, as written and in order (a `cargo` on
the `PATH` recorded each argument), and the test fails when the release build is not;
2026-11-24, the port, by the command's tests on rustc and Cargo 1.100.0 on Linux 6.8 (a
program that binds a port of its own and never reads `PORT` was profiled with `--port`
naming that port, in both spellings; a `PORT` in the environment that a listener held, and
one that is no number, changed nothing of a build without `--port`; a `--port` that is no
port number, given twice or without `--profile-from`, and one a listener held were refused
with nothing built; one a listener took while the copy was being built was refused before
the copy or the command ran; a listener on `[::1]` alone was seen; and the look did not
take a connection that met itself for a listener); 2026-11-24, that meeting, by a script
of plain connects on Linux 6.8.0 with the range at 32768 to 60999: to an even port of the
range that nothing listened on, the 14,542nd connection to `127.0.0.1` and the 4,432nd to
`[::1]` met themselves, five and four in 200,000, and none in 200,000 to `127.0.0.1` at an
odd port of the range or at port 8443; 2026-11-24, the lock's order, the look after the
copy and a listener's queue, on rustc and Cargo 1.100.0 on Linux 6.18 (by the command's
tests, a build that named a port a listener held, in a target directory whose lock was
held, was told of the build that is running, and a listener that took the named port once
the copy had started, the copy still starting when its command ended, answered the wait
and the command and stopped the build at the look after the copy had exited, where the
same build without that look ended with its release built, the tests in five runs and
the build without the look in one; by a throwaway
test, a standard-library listener that accepted nothing answered 129 looks and not the
130th, which then read the port as free, in each of two runs); 2026-11-24, the look before
the copy is stopped, a listener beside the copy and the earlier port tests on this kernel,
by the command's tests on rustc and Cargo 1.100.0 on Linux 6.18 (a listener that took the
named port once the copy had started, answered the wait and closed while the command ran,
the copy still starting when the command ended, stopped the build at the look before the
copy was stopped, in three runs, where the same build without that look ended with its
release built, in one; a listener bound on `[::1]` at the named port while a copy bound on
`127.0.0.1` ran its command stopped the build at the look after the copy, in four runs,
where a build whose looks went to `127.0.0.1` alone ended with its release built, in one;
and the tests the entry for Linux 6.8 lists passed here in each of three runs, and in one
more with their output shown the listener on `[::1]` alone was seen and a connection met
itself and was not taken for a listener, neither test returning without testing);
2026-11-24, what the two later looks do not see, two sockets that share an address, and
what a refusal at the first look leaves, on rustc and Cargo 1.100.0 on Linux 6.18 (by the
command's tests, in each of nine runs, a program that took the named port once the copy
had started, answered the wait and the command's one request and left, the copy binding
the port before the command ended, ended with the release built, and so did a program on
`[::1]` that answered the one request of a command beside a copy bound on `127.0.0.1` and
left before the command ended; in one run each, the first build stopped where the program
stayed and where the copy had not bound when the command ended, the second stopped where
the program stayed, and a request sent to the copy's own address was answered by the
copy; by a script of plain sockets on Python 3.13.5, two listeners that set
`SO_REUSEPORT` both bound `127.0.0.1` at one port and were given 20 and 20, 21 and 19, and
21 and 19 of 40 connections, a third socket without the option was refused, and so was a
second where neither set it, in three runs; and by the command's tests, a build refused
for a named port a listener held left `lock` alone under `target/corten-profile`, in a
directory that had no `target` before it); 2026-12-16, the retry, on rustc and Cargo
1.100.1 on Linux 7.0 (by the command's tests in release: a copy that could not bind the port
the build picked, because the fixture held it on another loopback address, exited before it
listened and was started once more on another port; the command ran once, against the second
copy, and only that copy's profile was merged; a copy that exited before it listened on a
picked port was reported twice with each copy's output, and once on a named port).
