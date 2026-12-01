using System.Net;

namespace ItemPage;

static class RecordRequest
{
    public static HttpRequestMessage Get(string path)
    {
        // SocketsHttpHandler can replay a bodyless request on HTTP/1.1 EOF before
        // headers even when the upstream counted the GET. Explicit empty content
        // with no Expect handshake prevents that retry without disabling the pool.
        var request = new HttpRequestMessage(HttpMethod.Get, path)
        {
            Version = HttpVersion.Version11,
            VersionPolicy = HttpVersionPolicy.RequestVersionExact,
            Content = new ByteArrayContent([])
        };
        request.Headers.ExpectContinue = false;
        return request;
    }
}
