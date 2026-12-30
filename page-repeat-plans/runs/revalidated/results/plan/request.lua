-- Only for a planned, content-free 304. wrk's 4xx/5xx error count must stay zero.
local threads = {}
function setup(thread) table.insert(threads, thread) end
seen = 0
matched = 0
local function header_ended(headers)
    local length_seen = false
    for name, value in pairs(headers) do
        local field = name:lower()
        if field == "transfer-encoding" then return false end
        if field == "content-length" then
            if length_seen or not value:match("^[ \t]*0[ \t]*$") then return false end
            length_seen = true
        end
    end
    return true
end
function response(status, headers, body)
    seen = seen + 1
    if status == 304 and #body == 0 and header_ended(headers) then matched = matched + 1 end
end
function done(summary)
    local replies, right = 0, 0
    for _, thread in ipairs(threads) do
        replies = replies + thread:get("seen")
        right = right + thread:get("matched")
    end
    local n, e = summary.requests, summary.errors
    local wrong = replies - right
    if replies ~= n or e.status ~= 0 then wrong = math.max(1, wrong) end
    io.write(string.format("RESULT %d %d %d %d %d %d\n", n, e.connect, e.read, e.write, wrong, e.timeout))
end

local batch = ("GET /same HTTP/1.1\013\010Host: 127.0.0.1:" .. assert(os.getenv("PLACEMENT_REQUEST_PORT")) .. "\013\010User-Agent: Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0\013\010Accept: text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8\013\010Accept-Language: en-US,en;q=0.5\013\010Accept-Encoding: gzip, deflate, br, zstd\013\010Sec-Fetch-Dest: document\013\010Sec-Fetch-Mode: navigate\013\010Sec-Fetch-Site: none\013\010If-None-Match: *\013\010\013\010"):rep(1)
request = function() return batch end
