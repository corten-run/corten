import socket,subprocess,sys,time,os,re
# serve.py <dir>: the server's own cost a request, base and fold in turn, one keep-alive connection.
d=sys.argv[1]; rounds=int(sys.argv[2]); n=int(sys.argv[3])
B="Host: 127.0.0.1\r\nUser-Agent: Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0\r\nAccept: text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8\r\nAccept-Language: en-US,en;q=0.5\r\nAccept-Encoding: %s\r\nConnection: keep-alive\r\nUpgrade-Insecure-Requests: 1\r\n"
Z="gzip, deflate, br, zstd"
CASES={"page-browser":("/page",B%Z),"page-304":("/page",B%Z+"If-None-Match: TAG\r\n"),"page-stale":("/page",B%Z+"If-None-Match: W/\"0000000000000000\"\r\n"),"page-plain":("/page",B%"identity"),"page-gzip":("/page",B%"gzip"),"text-browser":("/text",B%Z)}
def read(s,buf):
    while b"\r\n\r\n" not in buf: buf+=s.recv(65536)
    h,_,rest=buf.partition(b"\r\n\r\n")
    m=re.search(rb"content-length: (\d+)",h,re.I); need=int(m[1]) if m else 0
    if h[9:12]==b"304": need=0
    while len(rest)<need: rest+=s.recv(65536)
    return h,rest[:need],rest[need:]
def run(s,req,n):
    buf=b""
    for _ in range(n):
        s.sendall(req); h,b,buf=read(s,buf)
    return h,b
out={}
for r in range(rounds):
  for name in (("base","head") if r%2==0 else ("head","base")):
    port=18700+r%50
    p=subprocess.Popen(["taskset","-c","12",f"{d}/probe-{name}",str(port),"pages"],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,env={**os.environ,"TOKIO_WORKER_THREADS":"1"})
    for _ in range(100):
        try: s=socket.create_connection(("127.0.0.1",port)); break
        except OSError: time.sleep(.05)
    s.setsockopt(socket.IPPROTO_TCP,socket.TCP_NODELAY,1)
    for c,(path,heads) in CASES.items():
        if "TAG" in heads:
            h,_=run(s,f"GET {path} HTTP/1.1\r\n{B%Z}\r\n".encode(),1); heads=heads.replace("TAG",re.search(rb"(?i)etag: (\S+)",h)[1].decode())
        req=f"GET {path} HTTP/1.1\r\n{heads}\r\n".encode()
        h,b=run(s,req,300)
        assert h[9:12]==(b"304" if c=="page-304" else b"200"),h; r==0 and print(name,c,h.split(b"\r\n")[0],"body",len(b))
        f=f"{d}/perf.out"
        q=subprocess.Popen(["perf","stat","-x,","-o",f,"-e","instructions:u,cycles:u,cycles:k,task-clock","-p",str(p.pid)])
        time.sleep(.15); run(s,req,n); q.send_signal(2); q.wait()
        v=[float(l.split(",")[0])/n for l in open(f) if re.match(r"[\d.]+,",l)]; print("round",r,name,c,*("%.1f"%(x*(1e6 if i==3 else 1)) for i,x in enumerate(v)))
        (out.setdefault((c,name),[]).append(v) if len(v)==4 else print("dropped",c,name,len(v)))
    s.close(); p.terminate(); p.wait()
def md(x): x=sorted(x); return x[len(x)//2],x[len(x)//4],x[3*len(x)//4]
for c in CASES:
  for name in ("base","head"):
    rows=out[(c,name)]
    print(c,name," | ".join("%s %.0f (%.0f-%.0f)"%((k,)+md([r[i] for r in rows])) for i,k in enumerate(["instr:u","cycles:u","cycles:k","task ms*1e6"])) if False else [tuple(round(y*(1e6 if i==3 else 1)) for y in md([r[i] for r in rows])) for i in range(4)])