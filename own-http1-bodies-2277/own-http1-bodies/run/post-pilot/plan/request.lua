-- A GET of the URL on wrk's command line, with no header of its own.

done = function(summary, latency, requests)
    io.write(string.format("RESULT %d %d %d %d %d %d\n", summary.requests, summary.errors.connect,
        summary.errors.read, summary.errors.write, summary.errors.status, summary.errors.timeout))
end

local batch = ("POST /baseline11?a=1&b=2 HTTP/1.1\013\010Host: 127.0.0.1:" .. assert(os.getenv("PLACEMENT_REQUEST_PORT")) .. "\013\010Content-Type: text/plain\013\010Content-Length: 2\013\010\013\01020"):rep(1)
request = function() return batch end
