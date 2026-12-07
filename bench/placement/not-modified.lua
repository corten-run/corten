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
