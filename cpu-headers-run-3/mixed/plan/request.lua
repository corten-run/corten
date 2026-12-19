-- A GET of the URL on wrk's command line, with no header of its own.

done = function(summary, latency, requests)
    io.write(string.format("RESULT %d %d %d %d %d %d\n", summary.requests, summary.errors.connect,
        summary.errors.read, summary.errors.write, summary.errors.status, summary.errors.timeout))
end

local batch = ("GET /api/read/7 HTTP/1.1\013\010" .. "Host: localhost\013\010User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:159.0) Gecko/20100101 Firefox/159.0\013\010Accept: application/json\013\010Accept-Language: en-US\013\010Accept-Encoding: identity\013\010Referer: http://localhost/\013\010Sec-Fetch-Dest: empty\013\010Sec-Fetch-Mode: cors\013\010Sec-Fetch-Site: same-origin\013\010Priority: u=4\013\010\013\010" .. "GET /text HTTP/1.1\013\010" .. "Host: localhost\013\010User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:159.0) Gecko/20100101 Firefox/159.0\013\010Accept: application/json\013\010Accept-Language: en-US\013\010Accept-Encoding: identity\013\010Referer: http://localhost/\013\010Sec-Fetch-Dest: empty\013\010Sec-Fetch-Mode: cors\013\010Sec-Fetch-Site: same-origin\013\010Priority: u=4\013\010\013\010"):rep(1)
request = function() return batch end
