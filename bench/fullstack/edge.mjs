// Hardening's TLS and HTTP/2 edge proxies to each app over HTTP/1.1.

// nginx 1.31.11 since 2026-12-11; rounds before it ran 1.31.10 (from 2026-11-26), 1.31.9 (from 2026-11-20) or 1.29.8 (a round's load step records the
// image in edge.json; its browser step does not, and runs this checkout's), so compare edge numbers across those changes as a changed input.
export const edgeImage = "nginx:1.31.11-alpine@sha256:05bbdd396baa23e1a0d84ea5d8794b5fc2ff3f1039570159041fd859d7fec96e";
/** Makes the edge's key and certificate (P-256) into the edge's volume before it starts. */
export const edgeCertImage = "alpine/openssl@sha256:6821afa2476e11be343f29275f2ca24291720ff0a7148bd131fd8e314ff26d9e";
/** Each app's port at the edge: its own port plus this, the same inside the network and outside. */
export const edgeOffset = 1000;
/** How many CPUs the edge may use: the cores BENCH_EDGE_CPUS lists ("4-7", "4,6"), or four. */
export const edgeCores = (/** @type {string | undefined} */ set = process.env.BENCH_EDGE_CPUS) =>
  set ? set.split(",").reduce((n, part) => { const [a, b = a] = part.split("-").map(Number); return n + b - a + 1; }, 0) : 4;

/**
 * The nginx config: a worker a core, one server an app at its edge port, proxied to the app as k6
 * reaches it directly in the defaults tier (its container name, which Corten's host list has),
 * keeping up to 1,024 idle connections to it for less than Corten's header timeout (as
 * docs/guide/deploy.md#nginx does, with more connections, since k6 holds 256). No access log, no
 * compression of its own (the apps compress), no cache.
 * A deployment with a public authority passes it through instead of using the internal name.
 * @param {[string, { port: number, publicAuthority?: string }][]} apps @param {number} [workers]
 */
export const nginxConf = (apps, workers = edgeCores()) => [
  `worker_processes ${workers};`,
  "events { worker_connections 8192; }",
  "http {",
  "  access_log off;",
  // nginx closes a kept connection after 1,000 requests by default, on both sides: at a load
  // phase's rates that is a new handshake to k6 and a new connection to the app every few seconds.
  "  keepalive_requests 1000000;",
  // Resolve container addresses at runtime, including apps started after the edge.
  "  resolver 127.0.0.11 valid=1s ipv6=off;",
  ...apps.flatMap(([name, app]) => [
    `  upstream ${name} { zone ${name} 64k; server fsw-${name}:8080 resolve; keepalive 1024; keepalive_requests 1000000; keepalive_timeout 25s; }`,
    "  server {",
    // A socket a worker, so the kernel spreads new connections across the workers evenly.
    `    listen ${app.port + edgeOffset} ssl reuseport;`,
    "    http2 on;",
    "    ssl_certificate /cert/cert.pem;",
    "    ssl_certificate_key /cert/key.pem;",
    ...(app.publicAuthority ? [`    if ($http_host != "${app.publicAuthority}") { return 421; }`] : []),
    "    location / {",
    `      proxy_pass http://${name};`,
    "      proxy_http_version 1.1;",
    '      proxy_set_header Connection "";',
    app.publicAuthority ? "      proxy_set_header Host $http_host;" : `      proxy_set_header Host fsw-${name}:8080;`,
    ...(app.publicAuthority ? ["Forwarded", "X-Forwarded-Host", "X-Forwarded-Proto", "X-Forwarded-Port"]
      .map((header) => `      proxy_set_header ${header} "";`) : []),
    "    }",
    "  }",
  ]),
  "}",
].join("\n") + "\n";
