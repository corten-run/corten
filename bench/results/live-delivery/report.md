# live-delivery

Measured commit: `c996d50ee7c0e63e1b0500f2c9967fac0bd16b9d`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2027-01-01T05:08:39Z

Runner exit: 0

5 passes, each with a fresh container per app and a different app first. The app has one CPU and 1 GiB. 10 messages/s go to every client for 20 s. Figures are median [min–max] over the passes. One app is ahead of another only when their ranges do not overlap. A range covers one run on one host, so compare runs only on the same CPU model.

Delay is from when a message is published, or was due if the app held up the one before it, until a client has it. CPU is the whole container's, as a share of its one core. Missed, repeated, dropped and failed publishes are totals over the passes: messages a client never got, messages it got twice (not counted as delivered), connections that closed, and publishes the app did not accept. (4/5) means one pass of five failed or never got there. When the busiest load thread nears 100%, the load generator may be the limit, not the app.

### 1,000 clients

10,000 deliveries/s offered.

| Adapter | Delivered/s | Delay p50 ms | Delay p99 ms | CPU % | CPU µs per delivery | Memory MiB | Missed | Repeated | Dropped | Failed publishes | Busiest load thread % |
|---|---|---|---|---|---|---|---|---|---|---|---|
| corten | 9998 [9998–9999] | 8.6 [8.0–8.7] | 17.8 [17.8–18.0] | 16 [15–16] | 15.88 [14.71–16.08] | 13 [13–13] | 0 | 0 | 0 | 0 | 6 [6–7] |
| aspnet | 9998 [9998–9999] | 14.2 [13.5–15.9] | 34.1 [31.5–36.6] | 28 [26–30] | 27.61 [26.17–29.82] | 79 [78–79] | 0 | 0 | 0 | 0 | 6 [6–6] |
| phoenix | 9998 [9998–9999] | 13.2 [12.9–14.3] | 32.4 [31.1–33.7] | 27 [26–30] | 27.05 [26.45–29.59] | 228 [227–229] | 0 | 0 | 0 | 0 | 7 [6–7] |
| gin | 9998 [9998–9999] | 11.5 [10.8–12.0] | 24.4 [23.2–24.8] | 21 [19–21] | 20.54 [18.99–21.41] | 54 [53–54] | 0 | 0 | 0 | 0 | 6 [6–6] |
| drogon | 9998 [9998–9999] | 8.0 [7.2–8.4] | 17.1 [16.6–17.3] | 15 [13–16] | 15.23 [13.39–15.99] | 15 [15–16] | 0 | 0 | 0 | 0 | 6 [6–6] |
| leptos | 9998 [9998–9998] | 9.4 [9.0–10.1] | 20.0 [19.9–20.4] | 17 [17–19] | 17.31 [16.80–18.77] | 23 [23–23] | 0 | 0 | 0 | 0 | 6 [6–6] |

### 10,000 clients

100,000 deliveries/s offered.

| Adapter | Delivered/s | Delay p50 ms | Delay p99 ms | CPU % | CPU µs per delivery | Memory MiB | Missed | Repeated | Dropped | Failed publishes | Busiest load thread % |
|---|---|---|---|---|---|---|---|---|---|---|---|
| corten | 99858 [99800–100053] | 97.1 [89.5–111.4] | 234.4 [214.5–238.7] | 100 [100–100] | 10.01 [9.99–10.02] | 114 [114–115] | 0 | 0 | 0 | 0 | 27 [22–29] |
| aspnet | 47686 [44836–50283] | 5553.6 [5220.5–5559.9] | 10662.6 [10176.8–11114.4] | 100 [100–100] | 20.96 [19.88–22.26] | 314 [313–315] | 0 | 0 | 0 | 0 | 16 [15–17] |
| phoenix | 33085 [31723–34006] | 6585.0 [6213.4–7341.2] | 13430.6 [13274.3–13656.7] | 100 [100–100] | 30.22 [29.39–31.50] | 706 [703–712] | 0 | 0 | 0 | 0 | 13 [12–13] |
| gin | 99579 [99235–99720] | 258.9 [239.1–275.8] | 558.0 [467.1–620.1] | 100 [100–100] | 10.04 [10.03–10.07] | 490 [487–492] | 0 | 0 | 0 | 0 | 16 [15–17] |
| drogon | 66263 [54070–71890] | 3418.7 [3110.6–4649.2] | 6799.0 [5575.3–9238.7] | 100 [100–100] | 15.03 [13.85–18.43] | 122 [122–122] | 0 | 0 | 0 | 0 | 40 [21–43] |
| leptos | 99801 [99767–100033] | 122.0 [118.3–132.8] | 271.0 [266.9–277.7] | 100 [100–100] | 10.02 [9.99–10.02] | 214 [214–215] | 0 | 0 | 0 | 0 | 19 [18–20] |

### Memory per connection

The growth from 1,000 to 10,000 clients, divided by the clients added.

| Adapter | KiB per connection |
|---|---|
| corten | 11.5 [11.5–11.5] |
| aspnet | 26.8 [26.6–26.8] |
| phoenix | 54.4 [54.0–55.1] |
| gin | 49.6 [49.3–49.9] |
| drogon | 12.1 [12.1–12.2] |
| leptos | 21.8 [21.7–21.8] |

### Every client reconnects at once

All 10,000 connections close together while messages continue, as when a deploy replaces the server. The process itself does not restart. A client is back when it has a message published after it went. Missed counts the messages each client never got: a plain stream has no way to ask for them, and Corten's feed resumes from where it stopped. An app that could not keep up with this many clients above starts this test already behind, so its time includes catching up.

| Adapter | Clients back | Half back ms | All back ms | Missed per client |
|---|---|---|---|---|
| corten | 10000 [10000–10000] | 1125 [1066–1249] | 2048 [1954–2228] | 0.0 [0.0–0.0] |
| aspnet | 10000 [10000–10000] | 4389 [4090–4478] | 5423 [4474–5808] | 3.1 [2.7–3.9] |
| phoenix | 10000 [10000–10000] | 18468 [16799–19080] | 30701 [23765–40276] | 60.5 [35.2–124.6] |
| gin | 10000 [10000–10000] | 2049 [1897–2180] | 3440 [2915–3625] | 11.8 [7.4–17.2] |
| drogon | 10000 [10000–10000] | 2283 [1883–2562] | 32042 [28766–42203] | 54.7 [45.7–72.4] |
| leptos | 10000 [10000–10000] | 1356 [1276–1380] | 2312 [2151–2482] | 13.6 [12.6–13.8] |
