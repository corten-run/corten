-- Only for a planned, content-free 304. wrk's 4xx/5xx error count must stay zero.
local threads = {}
function setup(thread) table.insert(threads, thread) end
seen = 0
matched = 0
function response(status, headers, body)
    seen = seen + 1
    if status == 304 and #body == 0 then matched = matched + 1 end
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
