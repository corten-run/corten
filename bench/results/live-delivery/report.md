# live-delivery

Measured commit: `624716246774c24120480134d0a3080a0d399079`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-29T05:05:23Z

Runner exit: 0

5 passes, each with a fresh container per app and a different app first. The app has one CPU and 1 GiB. 10 messages/s go to every client for 20 s. Figures are median [min–max] over the passes. One app is ahead of another only when their ranges do not overlap. A range covers one run on one host, so compare runs only on the same CPU model.

Delay is from when a message is published, or was due if the app held up the one before it, until a client has it. CPU is the whole container's, as a share of its one core. Missed, repeated, dropped and failed publishes are totals over the passes: messages a client never got, messages it got twice (not counted as delivered), connections that closed, and publishes the app did not accept. (4/5) means one pass of five failed or never got there. When the busiest load thread nears 100%, the load generator may be the limit, not the app.

### 1,000 clients

10,000 deliveries/s offered.

| Adapter | Delivered/s | Delay p50 ms | Delay p99 ms | CPU % | CPU µs per delivery | Memory MiB | Missed | Repeated | Dropped | Failed publishes | Busiest load thread % |
|---|---|---|---|---|---|---|---|---|---|---|---|
| corten | 9998 [9998–9999] | 6.7 [6.6–8.6] | 15.2 [14.9–17.6] | 13 [12–16] | 12.65 [12.47–16.15] | 10 [10–10] | 0 | 0 | 0 | 0 | 6 [6–7] |
| aspnet | 9998 [9998–9999] | 11.1 [9.6–13.5] | 26.1 [21.2–31.1] | 23 [20–26] | 22.52 [19.65–26.45] | 69 [69–69] | 0 | 0 | 0 | 0 | 5 [5–6] |
| phoenix | 9999 [9998–9999] | 12.3 [10.3–14.6] | 30.1 [26.2–31.7] | 25 [21–30] | 25.25 [21.07–30.25] | 225 [225–227] | 0 | 0 | 0 | 0 | 7 [5–7] |
| gin | 9999 [9998–9999] | 8.9 [8.5–12.7] | 22.3 [19.2–25.7] | 17 [16–23] | 16.68 [15.66–23.03] | 50 [49–50] | 0 | 0 | 0 | 0 | 6 [5–7] |
| drogon | 9998 [9998–9999] | 6.7 [6.3–7.7] | 14.8 [14.5–17.0] | 13 [12–15] | 12.94 [12.30–14.74] | 12 [12–13] | 0 | 0 | 0 | 0 | 5 [5–5] |
| leptos | 9998 [9998–9999] | 7.7 [7.2–8.9] | 17.7 [17.1–19.9] | 15 [14–17] | 14.91 [13.87–16.79] | 20 [20–20] | 0 | 0 | 0 | 0 | 5 [5–6] |

### 10,000 clients

100,000 deliveries/s offered.

| Adapter | Delivered/s | Delay p50 ms | Delay p99 ms | CPU % | CPU µs per delivery | Memory MiB | Missed | Repeated | Dropped | Failed publishes | Busiest load thread % |
|---|---|---|---|---|---|---|---|---|---|---|---|
| corten | 99894 [99861–100053] | 96.6 [94.6–109.8] | 234.1 [226.7–238.4] | 100 [100–100] | 10.01 [9.99–10.01] | 91 [91–91] | 0 | 0 | 0 | 0 | 23 [22–26] |
| aspnet | 52923 [45268–56106] | 4860.7 [4325.2–5797.8] | 9572.2 [8855.9–11152.3] | 100 [100–100] | 18.89 [17.81–22.08] | 286 [286–289] | 0 | 0 | 0 | 0 | 15 [14–17] |
| phoenix | 35098 [33974–37595] | 6035.1 [5569.3–6734.5] | 13035.1 [12509.0–13256.3] | 100 [100–100] | 28.45 [26.57–29.40] | 682 [679–683] | 0 | 0 | 0 | 0 | 13 [12–14] |
| gin | 99654 [99086–99719] | 257.9 [231.3–267.6] | 553.8 [461.8–565.4] | 100 [100–100] | 10.03 [10.03–10.09] | 466 [461–470] | 0 | 0 | 0 | 0 | 17 [16–17] |
| drogon | 63272 [53481–71593] | 3780.1 [3249.5–5061.8] | 7331.0 [5734.3–9322.2] | 100 [100–100] | 15.74 [13.91–18.63] | 99 [99–99] | 0 | 0 | 0 | 0 | 37 [19–44] |
| leptos | 99944 [99900–100068] | 101.1 [100.5–115.1] | 266.1 [260.2–273.4] | 100 [100–100] | 10.00 [9.99–10.01] | 191 [191–191] | 0 | 0 | 0 | 0 | 20 [19–22] |

### Memory per connection

The growth from 1,000 to 10,000 clients, divided by the clients added.

| Adapter | KiB per connection |
|---|---|
| corten | 9.2 [9.2–9.3] |
| aspnet | 24.7 [24.6–25.1] |
| phoenix | 51.9 [51.5–52.0] |
| gin | 47.4 [46.8–47.8] |
| drogon | 9.8 [9.8–9.8] |
| leptos | 19.5 [19.5–19.5] |

### Every client reconnects at once

All 10,000 connections close together while messages continue, as when a deploy replaces the server. The process itself does not restart. A client is back when it has a message published after it went. Missed counts the messages each client never got: a plain stream has no way to ask for them, and Corten's feed resumes from where it stopped. An app that could not keep up with this many clients above starts this test already behind, so its time includes catching up.

| Adapter | Clients back | Half back ms | All back ms | Missed per client |
|---|---|---|---|---|
| corten | 10000 [10000–10000] | 1156 [1053–1165] | 2043 [1981–2083] | 0.0 [0.0–0.0] |
| aspnet | 10000 [10000–10000] | 3949 [3801–4052] | 4551 [4061–5574] | 3.1 [2.7–4.7] |
| phoenix | 10000 [10000–10000] | 16134 [12544–16875] | 24686 [20712–37010] | 35.8 [30.2–60.0] |
| gin | 10000 [10000–10000] | 1895 [1893–1984] | 3066 [2668–3714] | 10.6 [9.9–13.4] |
| drogon | 10000 [10000–10000] | 1962 [1801–2378] | 21598 [20347–41741] | 44.3 [33.9–74.7] |
| leptos | 10000 [10000–10000] | 1376 [1247–1425] | 2308 [2118–2418] | 13.7 [12.8–14.1] |
