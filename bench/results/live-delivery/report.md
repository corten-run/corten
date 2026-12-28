# live-delivery

Measured commit: `ae83e0cf9bac878fae940332af46a656dd40e5f3`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz`, architecture: `x86_64`

Started (UTC): 2026-12-28T04:58:08Z

Runner exit: 0

5 passes, each with a fresh container per app and a different app first. The app has one CPU and 1 GiB. 10 messages/s go to every client for 20 s. Figures are median [min–max] over the passes. One app is ahead of another only when their ranges do not overlap. A range covers one run on one host, so compare runs only on the same CPU model.

Delay is from when a message is published, or was due if the app held up the one before it, until a client has it. CPU is the whole container's, as a share of its one core. Missed, repeated, dropped and failed publishes are totals over the passes: messages a client never got, messages it got twice (not counted as delivered), connections that closed, and publishes the app did not accept. (4/5) means one pass of five failed or never got there. When the busiest load thread nears 100%, the load generator may be the limit, not the app.

### 1,000 clients

10,000 deliveries/s offered.

| Adapter | Delivered/s | Delay p50 ms | Delay p99 ms | CPU % | CPU µs per delivery | Memory MiB | Missed | Repeated | Dropped | Failed publishes | Busiest load thread % |
|---|---|---|---|---|---|---|---|---|---|---|---|
| corten | 9998 [9998–9999] | 7.9 [7.5–8.1] | 16.4 [16.0–16.5] | 15 [14–15] | 14.60 [13.85–15.12] | 10 [10–10] | 0 | 0 | 0 | 0 | 5 [5–5] |
| aspnet | 9998 [9998–9999] | 13.7 [11.5–14.8] | 29.6 [24.3–34.5] | 27 [22–28] | 26.65 [22.47–28.15] | 74 [72–76] | 0 | 0 | 0 | 0 | 4 [4–5] |
| phoenix | 9999 [9998–9999] | 11.2 [10.8–11.6] | 24.7 [24.1–24.8] | 22 [22–23] | 22.26 [21.52–23.04] | 226 [226–227] | 0 | 0 | 0 | 0 | 4 [4–5] |
| gin | 9999 [9998–9999] | 10.8 [10.2–11.3] | 21.9 [21.3–22.0] | 19 [18–20] | 19.38 [18.06–20.03] | 51 [51–51] | 0 | 0 | 0 | 0 | 4 [4–5] |
| drogon | 9998 [9998–9999] | 7.0 [6.6–7.1] | 14.6 [14.5–14.8] | 13 [13–14] | 13.41 [12.67–13.55] | 12 [12–13] | 0 | 0 | 0 | 0 | 4 [4–4] |
| leptos | 9999 [9998–9999] | 8.7 [8.5–9.0] | 18.2 [18.1–18.3] | 16 [16–17] | 16.20 [15.82–16.78] | 20 [20–20] | 0 | 0 | 0 | 0 | 4 [4–4] |

### 10,000 clients

100,000 deliveries/s offered.

| Adapter | Delivered/s | Delay p50 ms | Delay p99 ms | CPU % | CPU µs per delivery | Memory MiB | Missed | Repeated | Dropped | Failed publishes | Busiest load thread % |
|---|---|---|---|---|---|---|---|---|---|---|---|
| corten | 99933 [99898–99975] | 81.3 [76.4–94.6] | 180.3 [175.8–217.5] | 100 [100–100] | 10.01 [10.00–10.01] | 91 [91–92] | 0 | 0 | 0 | 0 | 30 [17–32] |
| aspnet | 55925 [53801–57122] | 4644.3 [4289.0–5127.5] | 8965.3 [8744.7–9463.9] | 100 [100–100] | 17.87 [17.50–18.58] | 290 [286–292] | 0 | 0 | 0 | 0 | 13 [13–13] |
| phoenix | 38488 [38235–41847] | 5814.9 [5448.2–6058.9] | 12161.7 [11593.4–12380.8] | 100 [100–100] | 25.95 [23.86–26.12] | 774 [766–775] | 0 | 0 | 0 | 0 | 11 [11–12] |
| gin | 99700 [87173–105081] | 259.6 [223.6–1611.7] | 607.7 [446.6–2745.2] | 100 [100–100] | 10.03 [9.51–11.47] | 469 [469–471] | 0 | 0 | 0 | 0 | 13 [12–13] |
| drogon | 76631 [71741–79230] | 2410.1 [1960.5–2889.6] | 4735.9 [4201.0–5654.5] | 100 [100–100] | 13.00 [12.56–13.88] | 99 [99–99] | 0 | 0 | 0 | 0 | 32 [30–34] |
| leptos | 99945 [99834–100152] | 106.6 [98.1–114.3] | 246.9 [243.1–251.9] | 100 [100–100] | 10.00 [9.98–10.02] | 191 [191–192] | 0 | 0 | 0 | 0 | 15 [15–19] |

### Memory per connection

The growth from 1,000 to 10,000 clients, divided by the clients added.

| Adapter | KiB per connection |
|---|---|
| corten | 9.2 [9.2–9.3] |
| aspnet | 24.5 [23.8–25.0] |
| phoenix | 62.2 [61.4–62.5] |
| gin | 47.5 [47.5–47.8] |
| drogon | 9.8 [9.8–9.8] |
| leptos | 19.5 [19.5–19.5] |

### Every client reconnects at once

All 10,000 connections close together while messages continue, as when a deploy replaces the server. The process itself does not restart. A client is back when it has a message published after it went. Missed counts the messages each client never got: a plain stream has no way to ask for them, and Corten's feed resumes from where it stopped. An app that could not keep up with this many clients above starts this test already behind, so its time includes catching up.

| Adapter | Clients back | Half back ms | All back ms | Missed per client |
|---|---|---|---|---|
| corten | 10000 [10000–10000] | 928 [841–931] | 1603 [1491–1642] | 0.0 [0.0–0.0] |
| aspnet | 10000 [10000–10000] | 2890 [2785–2980] | 4057 [3923–5369] | 4.0 [3.5–4.3] |
| phoenix | 10000 [10000–10000] | 13525 [12111–14265] | 20867 [19333–34179] | 59.5 [37.0–88.1] |
| gin | 10000 [10000–10000] | 1735 [1496–1855] | 2851 [2322–3064] | 10.7 [7.7–13.0] |
| drogon | 10000 [10000–10000] | 1178 [1085–1388] | 23721 [15880–27634] | 35.3 [30.7–48.6] |
| leptos | 10000 [10000–10000] | 1102 [1014–1121] | 1939 [1865–2026] | 10.9 [10.4–11.2] |
