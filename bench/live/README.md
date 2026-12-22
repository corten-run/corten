# Live Delivery

How many live updates one server core can push, what each costs, and how fast every client
comes back when all of them reconnect at once, as they do when a deploy replaces the server.

```sh
node bench/remote.mjs --group live-delivery
```

That runs the group on a throwaway droplet (see the [remote runner](../REMOTE.md)). Locally,
`node bench/live/run.mjs <round>` runs the same thing where Docker has at least four CPUs, and
`--apps`, `--clients`, `--passes` and `--seconds` make it shorter. A local run checks that the
apps work; it is not a timing. Whether recovery is correct is
[Recoverable Live](../recoverable-live/README.md)'s question.

## The apps

Each app holds its subscribers the way the framework pushes to browsers, and sends every
published message to every client:

1. Corten: a keyed feed (`apps/corten`). A client loads the snapshot and follows its live stream.
2. Phoenix: Phoenix Channels over a WebSocket.
3. ASP.NET Core, Gin, Drogon and Leptos: server-sent events.

All but Corten are the apps in `bench/fullstack/apps`. The app has one CPU and 1 GiB. The clients
(`client.mjs`) run in another container on every CPU from the third up, one thread each.

## What is measured

A round is five passes. Each pass gives every app a fresh container and starts with a different
app. In a pass, at 1,000 connected clients and then at 10,000:

1. Messages are published at 10 a second for 5 seconds that do not count, then for 20 that do.
   They go out one at a time, so a publish the server answers late holds up the next.
2. **Delivered/s** counts messages reaching clients in those 20 seconds.
3. **Delay** is from just before a message is published until a client has it, for every message
   and every client. A message held up by the one before counts from when it was due, so an app
   that falls behind shows it.
4. **CPU** is what the app's whole container used, as a share of one core and per delivery. A full
   core does not mean an app fell behind: Delivered/s and delay say that.
5. **Memory** is the container's, without page cache. Memory per connection is the growth from
   1,000 to 10,000 clients, divided by the 9,000 added.
6. **Missed** counts messages a client never got, **repeated** those it got twice, which are not
   deliveries, and **dropped** connections that closed. A level that cannot connect all its
   clients fails the pass.

Then every one of the 10,000 connections is closed at once and reopened while messages continue.
A client is back when it has a message published after it went. A refused client tries again after
500 ms. This is the burst a deploy causes, not a process restart: the server keeps running, so its
start time is not in the figure. A plain stream has no way to ask for what it missed meanwhile.
Corten's feed resumes from the last message each client had, so its catching up is in its time.

The report also shows how busy the busiest client thread was. Near 100% the load generator may be
the limit, and that app's figures are a floor for the app, not its capacity.

## Results

`results/<round>/summary.json` keeps every pass, including a failed one with its error. The report
gives the median and range over the passes, and one app is ahead of another only when their ranges
do not overlap. Publish with [publish.mjs](../results/publish.mjs).

`node --test bench/live/client.test.mjs` checks the client's counting against a small server that
skips, repeats and drops on purpose.
