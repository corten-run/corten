# <a id="choice-deadline-body"></a>**A deadline that passes while the handler waits for more of the request body is the client's 408; the idle time stays a minute and the deadline 30 seconds.**

[Back to the design index](../design.md#choices)

RFC 9110 gives
408 to a request the server did not receive whole in the time it was prepared to wait, and at
such a deadline the body has not arrived whole: the client stopped, or is sending slower than
the deadline allows (a server too busy to read its socket looks the same). So at the deadline
Corten asks what the handler's last poll waited for: more of the body is the 408
(`Failure::Failed`, as `?` on `UploadError::Stalled` gives), more of a body over an
`Upload`'s or a `pieces_up_to` limit that is being read past is the 413 that read gives, and
anything else is the 503 (`Failure::TimedOut`). A handler that read the whole body and then
took too long, or never read it, is the server's 503. `bytes_up_to`'s read past is a body
wait like any other, the 408, since its handler answers an oversized body in a shape of its
own that the deadline cannot give. The 408 is warned of as the 503 is, since a large upload
still being sent at the deadline says the deadline is too short for it. The mark is one
thread-local value: the body `corten::serve` hands the router sets it when a read waits, a
read past a limit sets it to that limit, and the deadline clears it before each poll of the
handler, so nothing is allocated. The connection gives a bodiless request `Body::empty()`: no
stream, no allocation and no read that can wait. The reference connection's historical
representation used a zero-sized value behind the body box
([#2172 A request without a body still has its finished incoming body wrapped and boxed, one allocation and about 100 instructions a request](https://github.com/corten-run/corten/issues/2172)).
A request served another way is not marked as waiting for
the body, so its deadline is the 503 there (a read past a limit is still marked). Not chosen:
an idle time under the deadline (any route whose deadline is set lower brings the 503 back,
and nginx's `client_body_timeout`, whose minute the idle time follows, is usually what a proxy
in front already uses); a deadline that starts after the body has arrived (a client that sends
slowly would then hold a handler's slot past any bound); `Body::empty()` for a body that has
ended, which needs no type of its own and is what a request made in process already brings.
Counted as the body that holds nothing was, against the same base, it makes the same
allocations and, by the two counts' medians, runs fewer instructions a request: 4 to 7
fewer in the cases whose handler does not take the request's body, 45 to 47 fewer in the
`get` cases, whose handler does, and the same in the two with a body. It changes two
answers, and the issue asked that each stay as it was: a handler's request body prints as
`Body(empty)` where it printed `Body(..)`, and it is one held whole, which only `corten dev`
reads, of an answer made of its request's body. Two trials under `corten dev`, a `Public`
answer made of its request's body over a socket and a `Public` page of no bytes, were each
told the same thing with either body: an answer of no bytes is refused as empty before
whether it is held whole is read.

Stands on: reasoned (Corten supplies `Body::empty()` for a body with no length or length zero);
platform (hyper's historical reference behavior serving HTTP/1.1: a request with no length or a length of zero,
with `Expect: 100-continue` or asking to switch protocols as without, is handed on with a
body that has ended, is no bytes long and has no channel to the connection behind it, and
any other with one that has not ended, a chunked one whatever it holds); platform (RFC 9110,
section 15.5.9: 408 Request Timeout); reasoned (the wait is
known where the deadline is, in the same poll, so the mark reads that poll's wait and needs no
allocation); reasoned (the historical zero-sized value behind the body box allocated nothing; the body handed
on for one that has ended has none, which the socket test reads as a size of zero where a
chunked or sized body's is not); measured (`bench/request-cost` in a Linux container, taken
once, three counts a case and one profile of 1,000 requests for a case's allocations,
`15838d5d8` against `e733f3d88`: one allocation a request fewer in each of the 17 cases
without a body and the same in the two with one; 86 to 153 instructions a request fewer in
the first and 6 and 7 more in the second; and of the three idle readings, three runs a build
over 5,000 connections, head's median growth above base's by 8,192 bytes after three of a
browser's requests and by 12,288 before any byte, and 4,096 below it after one request. The
same kit on another host and on a hosted runner, `089b5a694` against `e8734f929`, each taken
once, counted the same allocations in its ten cases and read the first of those above base
by 12,288 and by 8,192, and neither of the other two as a rise. No run says what those
pages are; nothing the change adds is held for a connection); measured (callgrind,
card-market's item page and its JSON over one keep-alive
connection, 1,300 requests less 300 over 1,000, three repeats each, medians and ranges: the
page 86,737 (86,721 to 86,743) instructions a request on `5dba8477` and 86,767 (86,761 to
86,779) with the mark, 30 more, a difference of 0.03%; its JSON 65,737 (65,736 to 65,764) and
65,761 (65,748 to 65,764), ranges that overlap, so no difference is shown).

Revisit when: a body read moves off the handler's task (a reader on a task of its own would
not mark the handler's thread; nor does one driven inside something that is not polled again
when the deadline's timer fires, such as a `FuturesUnordered` of reads, which is the 503
today), or Corten serves HTTP/2, where a body's reads would need the same mark and a test
that a stalled stream is the 408 while the connection's other streams go on, and where what
the HTTP/2 transport holds for a stream that ended with its headers is to be read before that body
is handed on without it; or the connection hands on a body it says has ended that still has
something to read or to release.

Last checked: 2026-12-08, the native body tests at `d4b01695d`, including bodies that keep HTTP/1.0 alive;
2026-11-07, the count on `e4d8281c` (`5dba8477` with this change), and the
socket tests at the default deadline; 2026-11-26, hyper 1.12.0 (`Cargo.lock`), its source
read for which request bodies have ended as they are handed on, with a socket test of each;
2026-11-27, the kit's count on `15838d5d8` against `e733f3d88` (valgrind 3.24.0, rustc
1.100.0), and the same count with `Body::empty()` in the body's place, which was not kept.
