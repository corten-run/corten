# live-delivery

Measured commit: `e07cb29764576749a0e23cf15d4a31f9ced1733d`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-27T05:02:04Z

Runner exit: 0

5 passes, each with a fresh container per app and a different app first. The app has one CPU and 1 GiB. 10 messages/s go to every client for 20 s. Figures are median [min–max] over the passes. One app is ahead of another only when their ranges do not overlap. A range covers one run on one host, so compare runs only on the same CPU model.

Delay is from when a message is published, or was due if the app held up the one before it, until a client has it. CPU is the whole container's, as a share of its one core. Missed, repeated, dropped and failed publishes are totals over the passes: messages a client never got, messages it got twice (not counted as delivered), connections that closed, and publishes the app did not accept. (4/5) means one pass of five failed or never got there. When the busiest load thread nears 100%, the load generator may be the limit, not the app.

### 1,000 clients

10,000 deliveries/s offered.

| Adapter | Delivered/s | Delay p50 ms | Delay p99 ms | CPU % | CPU µs per delivery | Memory MiB | Missed | Repeated | Dropped | Failed publishes | Busiest load thread % |
|---|---|---|---|---|---|---|---|---|---|---|---|
| corten | 9998 [9998–9998] | 8.6 [7.4–9.7] | 18.6 [13.6–19.0] | 16 [13–18] | 15.87 [13.15–17.84] | 10 [10–10] | 0 | 0 | 0 | 0 | 7 [6–7] |
| aspnet | 9998 [9998–9998] | 15.6 [13.1–17.6] | 36.0 [31.2–37.5] | 29 [26–31] | 28.90 [25.76–31.45] | 76 [72–77] | 0 | 0 | 0 | 0 | 6 [6–6] |
| phoenix | 9999 [9998–9999] | 13.7 [13.3–14.7] | 32.3 [31.8–33.8] | 28 [27–30] | 27.95 [26.65–30.18] | 225 [225–226] | 0 | 0 | 0 | 0 | 6 [6–7] |
| gin | 9998 [9998–9999] | 11.5 [11.0–13.9] | 25.1 [24.4–26.1] | 20 [19–25] | 20.49 [19.42–25.05] | 51 [50–51] | 0 | 0 | 0 | 0 | 6 [5–7] |
| drogon | 9998 [9998–9998] | 8.3 [7.0–9.6] | 18.4 [17.0–18.6] | 16 [13–18] | 15.87 [13.21–18.20] | 12 [12–12] | 0 | 0 | 0 | 0 | 6 [5–6] |
| leptos | 9998 [9998–9998] | 9.4 [8.7–10.4] | 21.1 [19.7–21.8] | 17 [16–19] | 17.48 [15.71–19.35] | 20 [20–20] | 0 | 0 | 0 | 0 | 6 [6–6] |

### 10,000 clients

100,000 deliveries/s offered.

| Adapter | Delivered/s | Delay p50 ms | Delay p99 ms | CPU % | CPU µs per delivery | Memory MiB | Missed | Repeated | Dropped | Failed publishes | Busiest load thread % |
|---|---|---|---|---|---|---|---|---|---|---|---|
| corten | 99922 [99888–100091] | 103.3 [83.2–110.2] | 252.5 [189.1–258.1] | 100 [100–100] | 10.00 [9.99–10.01] | 91 [91–91] | 0 | 0 | 0 | 0 | 25 [22–38] |
| aspnet | 47033 [42544–49194] | 5430.6 [5100.2–5775.0] | 10900.3 [10475.9–11614.1] | 100 [100–100] | 21.25 [20.32–23.49] | 290 [289–291] | 0 | 0 | 0 | 0 | 16 [15–17] |
| phoenix | 34146 [30177–35391] | 6366.2 [5915.1–6395.0] | 13181.8 [12852.9–13955.6] | 100 [100–100] | 29.24 [28.22–33.10] | 770 [768–775] | 0 | 0 | 0 | 0 | 13 [12–14] |
| gin | 99505 [99317–105029] | 267.6 [260.2–280.8] | 635.4 [536.6–1293.6] | 100 [100–100] | 10.05 [9.52–10.07] | 468 [466–472] | 0 | 0 | 0 | 0 | 16 [13–18] |
| drogon | 58761 [45365–66452] | 5894.0 [3204.9–6300.2] | 8224.3 [6642.3–10886.8] | 100 [100–100] | 16.95 [14.98–21.97] | 99 [99–99] | 0 | 0 | 0 | 0 | 29 [18–34] |
| leptos | 99923 [99895–100183] | 117.1 [114.8–124.4] | 278.8 [234.5–313.0] | 100 [100–100] | 10.00 [9.98–10.01] | 191 [191–191] | 0 | 0 | 0 | 0 | 20 [19–23] |

### Memory per connection

The growth from 1,000 to 10,000 clients, divided by the clients added.

| Adapter | KiB per connection |
|---|---|
| corten | 9.2 [9.2–9.2] |
| aspnet | 24.4 [24.3–24.8] |
| phoenix | 62.0 [61.9–62.6] |
| gin | 47.4 [47.1–47.9] |
| drogon | 9.8 [9.8–9.8] |
| leptos | 19.5 [19.5–19.5] |

### Every client reconnects at once

All 10,000 connections close together while messages continue, as when a deploy replaces the server. The process itself does not restart. A client is back when it has a message published after it went. Missed counts the messages each client never got: a plain stream has no way to ask for them, and Corten's feed resumes from where it stopped. An app that could not keep up with this many clients above starts this test already behind, so its time includes catching up.

| Adapter | Clients back | Half back ms | All back ms | Missed per client |
|---|---|---|---|---|
| corten | 10000 [10000–10000] | 1165 [1081–1270] | 2059 [2033–2189] | 0.0 [0.0–0.0] |
| aspnet | 10000 [10000–10000] | 4025 [3879–4180] | 5296 [4459–9238] | 3.3 [2.9–5.5] |
| phoenix | 10000 [10000–10000] | 14689 [13298–22148] | 25594 [22190–28193] | 43.4 [34.7–124.4] |
| gin | 10000 [10000–10000] | 2034 [1989–2057] | 3357 [3159–3438] | 12.4 [8.9–15.3] |
| drogon | 10000 [10000–10000] | 2282 [2180–2472] | 33311 [30833–43014] | 60.7 [54.2–66.4] |
| leptos | 10000 [10000–10000] | 1275 [1260–1382] | 2326 [2207–2404] | 13.3 [13.1–13.6] |
