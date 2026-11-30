-- A GET of the URL on wrk's command line, with no header of its own.

done = function(summary, latency, requests)
    io.write(string.format("RESULT %d %d %d %d %d %d\n", summary.requests, summary.errors.connect,
        summary.errors.read, summary.errors.write, summary.errors.status, summary.errors.timeout))
end

local batch = ("GET /baseline11?a=1&b=2 HTTP/1.1\013\010Host: 127.0.0.1:" .. assert(os.getenv("PLACEMENT_REQUEST_PORT")) .. "\013\010User-Agent: Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0\013\010Accept: text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8\013\010Accept-Language: en-US,en;q=0.5\013\010Accept-Encoding: gzip, deflate, br, zstd\013\010Sec-Fetch-Dest: document\013\010Sec-Fetch-Mode: navigate\013\010Sec-Fetch-Site: none\013\010\013\010"):rep(1)
request = function() return batch end
