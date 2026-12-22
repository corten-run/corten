# Recoverable Live

Run `node bench/remote.mjs --group recoverable-live` with the
[remote runner](../REMOTE.md). The [Live Delivery driver](../live/README.md)
builds Corten, Phoenix, Rails, Laravel, ASP.NET Core, Leptos and Topcoat.

In addition to normal delivery and a slow reader, each app must recover from
a disconnect, missed updates, an expired cursor and a gap in native delivery.
The first three faults publish 1, 3 and 1,027 writes while disconnected. The
driver checks the actual cursor, native replay or snapshot, visible rows,
effects and resource bounds. Recovery must finish within 10 seconds.

Only apps that pass all six journeys advance to 1, 2 and 4 simultaneous readers.
The group runs five times, as [Live Delivery](../live/README.md#results) does. The
driver writes `coverage.json` under `bench/recoverable-live/results/remote`, and
each pass's coverage, journey files (including `<app>-disconnect.json.gz`) and
fan-out measurements under `pass-1` to `pass-5` there. The report publishes how many journeys
each app passed, not how long recovery took: the apps reconnect by different
mechanisms (Corten's runtime retries on its own, the other clients reopen when
the driver reconnects them), so those times are not comparable.

See the [port contract](../live/PORTS.md) and [validation rules](../live/VALIDATION.md).
