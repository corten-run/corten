# pipe16n.py <port> <connections> <writes>: <connections> kept connections, each writing 16 GET /unstaged
# requests at a time and reading their 16 answers before its next write, as the pipelined placement
# workload does with wrk's 64 connections.
import socket, sys, threading
port, conns, writes = int(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3])
batch = b"GET /unstaged HTTP/1.1\r\nHost: localhost\r\n\r\n" * 16
done = []
def one():
    s = socket.create_connection(("127.0.0.1", port))
    s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
    for _ in range(writes):
        s.sendall(batch)
        got = b""
        while got.count(b"HTTP/1.1 200 ") < 16:
            chunk = s.recv(1 << 16)
            if not chunk:
                return
            got += chunk
    s.close()
    done.append(writes * 16)
threads = [threading.Thread(target=one) for _ in range(conns)]
for t in threads: t.start()
for t in threads: t.join()
print("answers", sum(done), file=sys.stderr)