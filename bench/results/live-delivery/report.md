# live-delivery

Measured commit: `cf73f7e97ea5b6db7e1920d72078097a2766fd7f`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-24T05:02:19Z

Runner exit: 0

5 passes, each with a fresh container per app and a different app first. The app has one CPU and 1 GiB. 10 messages/s go to every client for 20 s. Figures are median [min–max] over the passes. One app is ahead of another only when their ranges do not overlap. A range covers one run on one host, so compare runs only on the same CPU model.

Delay is from when a message is published, or was due if the app held up the one before it, until a client has it. CPU is the whole container's, as a share of its one core. Missed, repeated, dropped and failed publishes are totals over the passes: messages a client never got, messages it got twice (not counted as delivered), connections that closed, and publishes the app did not accept. (4/5) means one pass of five failed or never got there. When the busiest load thread nears 100%, the load generator may be the limit, not the app.

### 1,000 clients

10,000 deliveries/s offered.

| Adapter | Delivered/s | Delay p50 ms | Delay p99 ms | CPU % | CPU µs per delivery | Memory MiB | Missed | Repeated | Dropped | Failed publishes | Busiest load thread % |
|---|---|---|---|---|---|---|---|---|---|---|---|
| corten | 9998 [9998–9998] | 8.6 [8.1–9.2] | 19.1 [18.5–19.2] | 16 [15–17] | 15.75 [14.68–17.03] | 10 [10–10] | 0 | 0 | 0 | 0 | 6 [6–7] |
| aspnet | 9998 [9998–9999] | 15.0 [14.1–16.5] | 35.6 [31.6–36.4] | 28 [27–30] | 28.40 [26.88–30.33] | 75 [75–76] | 0 | 0 | 0 | 0 | 6 [6–6] |
| phoenix | 9998 [9998–9999] | 13.7 [12.9–14.7] | 33.0 [31.6–33.6] | 28 [27–31] | 28.33 [26.63–30.69] | 226 [225–227] | 0 | 0 | 0 | 0 | 7 [6–7] |
| gin | 9998 [9998–9998] | 11.2 [10.7–11.5] | 24.7 [24.1–25.3] | 20 [19–21] | 19.76 [18.80–20.66] | 51 [51–51] | 0 | 0 | 0 | 0 | 6 [5–6] |
| drogon | 9998 [9998–9999] | 8.0 [7.3–8.5] | 17.4 [17.3–17.6] | 15 [14–16] | 15.48 [13.90–16.16] | 12 [12–12] | 0 | 0 | 0 | 0 | 6 [6–6] |
| leptos | 9998 [9998–9998] | 9.3 [8.8–11.0] | 20.8 [20.2–21.0] | 17 [16–20] | 17.27 [15.91–20.19] | 20 [20–20] | 0 | 0 | 0 | 0 | 6 [6–6] |

### 10,000 clients

100,000 deliveries/s offered.

| Adapter | Delivered/s | Delay p50 ms | Delay p99 ms | CPU % | CPU µs per delivery | Memory MiB | Missed | Repeated | Dropped | Failed publishes | Busiest load thread % |
|---|---|---|---|---|---|---|---|---|---|---|---|
| corten | 99920 [99799–100153] | 95.8 [92.4–115.7] | 251.9 [247.3–257.5] | 100 [100–100] | 10.01 [9.98–10.02] | 91 [91–92] | 0 | 0 | 0 | 0 | 27 [22–30] |
| aspnet | 48451 [46668–50796] | 5117.8 [4853.2–5643.4] | 10392.5 [10083.8–10873.9] | 100 [100–100] | 20.63 [19.67–21.42] | 289 [289–290] | 0 | 0 | 0 | 0 | 17 [14–18] |
| phoenix | 32758 [32438–32851] | 6739.1 [6635.6–6816.4] | 13439.5 [13400.4–13551.0] | 100 [100–100] | 30.48 [30.40–30.79] | 775 [772–778] | 0 | 0 | 0 | 0 | 12 [12–14] |
| gin | 99516 [99320–100506] | 273.3 [253.1–280.5] | 573.8 [510.7–1145.3] | 100 [100–100] | 10.05 [9.95–10.07] | 465 [464–466] | 0 | 0 | 0 | 0 | 17 [14–18] |
| drogon | 48825 [44679–72196] | 4719.1 [2020.8–5582.1] | 10196.9 [5613.1–11076.1] | 100 [100–100] | 20.41 [13.79–22.31] | 99 [99–99] | 0 | 0 | 0 | 0 | 20 [19–46] |
| leptos | 99872 [99856–100166] | 119.4 [115.0–120.5] | 287.5 [277.6–291.8] | 100 [100–100] | 10.01 [9.98–10.01] | 191 [191–191] | 0 | 0 | 0 | 0 | 20 [18–22] |

### Memory per connection

The growth from 1,000 to 10,000 clients, divided by the clients added.

| Adapter | KiB per connection |
|---|---|
| corten | 9.2 [9.2–9.3] |
| aspnet | 24.4 [24.3–24.4] |
| phoenix | 62.5 [62.2–62.7] |
| gin | 47.1 [47.0–47.2] |
| drogon | 9.8 [9.8–9.8] |
| leptos | 19.5 [19.5–19.5] |

### Every client reconnects at once

All 10,000 connections close together while messages continue, as when a deploy replaces the server. The process itself does not restart. A client is back when it has a message published after it went. Missed counts the messages each client never got: a plain stream has no way to ask for them, and Corten's feed resumes from where it stopped. An app that could not keep up with this many clients above starts this test already behind, so its time includes catching up.

| Adapter | Clients back | Half back ms | All back ms | Missed per client |
|---|---|---|---|---|
| corten | 10000 [10000–10000] | 1166 [1060–1176] | 2086 [2011–2225] | 0.0 [0.0–0.0] |
| aspnet | 10000 [10000–10000] | 3853 [3739–4497] | 5438 [4839–5815] | 4.6 [3.1–4.8] |
| phoenix | 10000 [10000–10000] | 18029 [17253–20316] | 41126 [29123–46103] | 65.5 [41.7–87.0] |
| gin | 10000 [10000–10000] | 2049 [1959–2137] | 3306 [2945–3524] | 9.5 [5.3–14.9] |
| drogon | 10000 [10000–10000] | 2372 [2268–2483] | 33395 [21234–45478] | 56.9 [37.1–73.4] |
| leptos | 10000 [10000–10000] | 1351 [1262–1478] | 2294 [2262–2435] | 14.1 [13.2–14.9] |
