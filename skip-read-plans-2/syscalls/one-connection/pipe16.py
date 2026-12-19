# pipe16.py <port> <writes>: one kept connection that writes 16 GET /unstaged requests at a time
# and reads their 16 answers before the next write, as the pipelined placement workload does.
import socket, sys
port, writes = int(sys.argv[1]), int(sys.argv[2])
batch = b"GET /unstaged HTTP/1.1\r\nHost: localhost\r\n\r\n" * 16
s = socket.create_connection(("127.0.0.1", port))
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for _ in range(writes):
    s.sendall(batch)
    got = b""
    while got.count(b"HTTP/1.1 200 ") < 16:
        chunk = s.recv(1 << 16)
        if not chunk:
            sys.exit("closed early")
        got += chunk
s.close()
print("answers", writes * 16)