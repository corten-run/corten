# <a id="choice-background-work-app"></a>**Background work and other app integrations are the app's, not companion crates of Corten's.**

[Back to the design index](../design.md#choices)

Corten is the web layer of a server-rendered Rust app. It owns the request, rendering and
client seams, including the `Signal` contract that lets request work stop or finish at the
right boundary. A queue's lifecycle, retries and failure handling differ from a request's.
Every web app would pay for a queue in the core even when it does not use one, and the app's
vendor choice belongs with its domain and deployment. Corten therefore keeps persistence,
durable jobs, mail and notifications, and native clients outside the core. `corten::Signal`,
`Signal::finish` and `App::task` are the request-runtime boundary, not a queue or worker
product.

The audience and product signal in [Clarify Corten's framework promise, target apps and
non-goals](https://github.com/corten-run/corten/issues/3477) is that app authors need a clear
path through these integrations without having to guess whether Corten is a full application
platform. That signal supports recipes and adapters, not a second runtime in every app.

Stands on: reasoned (the architecture rule that Corten owns a gap it creates or that only it
can see, while domain, data and vendor decisions stay with the app); bet (most apps can choose
and operate their own queue, persistence and notification vendors without a Corten-owned
lifecycle); value (a small surface and deliberate dependencies, Values 5 and 6, and a request
that stops at the user's boundary, Value 1).

Revisit when: two or more example or pilot apps write the same in-process drain code against
`corten::Signal` that only the framework can do correctly; a request-path guarantee cannot be
kept by an external queue; app authors repeatedly need one Corten-owned integration contract
rather than an adapter; or the audience and product signal in [Clarify Corten's framework
promise, target apps and non-goals](https://github.com/corten-run/corten/issues/3477) changes
from a request for a clear boundary to measured adoption of a shared companion contract.

Last checked: 2026-12-19, at `320b6cf86e0b09c788339ee952f9bb8e177a6549`.
