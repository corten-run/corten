-- A GET of the URL on wrk's command line, with no header of its own.

done = function(summary, latency, requests)
    io.write(string.format("RESULT %d %d %d %d %d %d\n", summary.requests, summary.errors.connect,
        summary.errors.read, summary.errors.write, summary.errors.status, summary.errors.timeout))
end

local batch = ("POST /baseline11?a=1&b=2 HTTP/1.1\013\010" .. "Host: localhost:18081\013\010Content-Type: text/plain\013\010Transfer-Encoding: chunked\013\010\013\0101\013\0101\013\0101\013\0102\013\0101\013\0103\013\0101\013\0104\013\0101\013\0105\013\0101\013\0106\013\0101\013\0107\013\0101\013\0108\013\0101\013\0109\013\0101\013\0101\013\0101\013\0102\013\0101\013\0103\013\0101\013\0104\013\0101\013\0105\013\0101\013\0106\013\0101\013\0107\013\0101\013\0108\013\0101\013\0109\013\0100\013\010\013\010"):rep(1)
request = function() return batch end
