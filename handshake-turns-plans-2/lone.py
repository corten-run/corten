"""A lone newcomer: TLS connections to 127.0.0.1:8081 one at a time on an otherwise idle server,
each timed from connect() to the finished handshake and from there to its first answer.
Usage: python3 -I lone.py <count>. Prints JSON: per-connection handshake and request milliseconds."""
import json, socket, ssl, sys, time

ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT); ctx.check_hostname = False; ctx.verify_mode = ssl.CERT_NONE  # loopback-only fixture
shake, first = [], []
for i in range(int(sys.argv[1]) + 20):
    t0 = time.perf_counter()
    raw = socket.create_connection(('127.0.0.1', 8081)); raw.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
    s = ctx.wrap_socket(raw, server_hostname='localhost')
    t1 = time.perf_counter()
    s.sendall(b'GET /json/1?m=1 HTTP/1.1\r\nHost: localhost:8081\r\n\r\n')
    b = b''
    while b'"count":1' not in b:
        chunk = s.recv(65536); assert chunk, b
        b += chunk
    t2 = time.perf_counter()
    assert b.startswith(b'HTTP/1.1 200') and s.version() == 'TLSv1.3', b[:40]
    s.close()
    if i >= 20:  # the first 20 warm the server and this client
        shake.append((t1 - t0) * 1000); first.append((t2 - t1) * 1000)
print(json.dumps(dict(handshake_ms=shake, first_request_ms=first)))
