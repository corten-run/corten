using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using AngleSharp.Html.Parser;
using ItemPage;
using Microsoft.AspNetCore.Builder;
using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.Mvc.Testing;
using Microsoft.AspNetCore.TestHost;
using Microsoft.Extensions.DependencyInjection;
using Xunit;

public sealed class MarketplaceTests
{
    [Theory]
    [InlineData("catalog-lean", true)]
    [InlineData("defaults", false)]
    public async Task CatalogHeadersAreScopedToLeanDocuments(string profile, bool expected)
    {
        var previous = Environment.GetEnvironmentVariable("PROFILE");
        try
        {
            Environment.SetEnvironmentVariable("PROFILE", profile);
            using var app = new App(new Upstream());
            using var client = app.CreateClient();
            using var page = await client.GetAsync("/catalog/record_1", TestContext.Current.CancellationToken);
            using var json = await client.GetAsync("/api/catalog/record_1", TestContext.Current.CancellationToken);
            Assert.Equal(HttpStatusCode.OK, page.StatusCode);
            Assert.Equal(HttpStatusCode.OK, json.StatusCode);
            Assert.Equal(expected, page.Headers.Contains("Content-Security-Policy"));
            if (expected) Assert.Equal("same-origin", page.Headers.GetValues("Cross-Origin-Opener-Policy").Single());
            Assert.False(json.Headers.Contains("Content-Security-Policy"));
        }
        finally { Environment.SetEnvironmentVariable("PROFILE", previous); }
    }

    [Fact]
    public void CatalogLeanDisablesRateGuardsAndRetainsNativeKestrelTimers()
    {
        var previous = Environment.GetEnvironmentVariable("PROFILE");
        try
        {
            Environment.SetEnvironmentVariable("PROFILE", "catalog-lean");
            using var app = new App(new Upstream());
            using var client = app.CreateClient();
            var limits = app.Services.GetRequiredService<Microsoft.Extensions.Options.IOptions<Microsoft.AspNetCore.Server.Kestrel.Core.KestrelServerOptions>>().Value.Limits;
            var defaults = new Microsoft.AspNetCore.Server.Kestrel.Core.KestrelServerLimits();
            Assert.Equal(defaults.RequestHeadersTimeout, limits.RequestHeadersTimeout);
            Assert.Equal(defaults.KeepAliveTimeout, limits.KeepAliveTimeout);
            Assert.Null(limits.MinRequestBodyDataRate);
            Assert.Null(limits.MinResponseDataRate);
        }
        finally { Environment.SetEnvironmentVariable("PROFILE", previous); }
    }

    static string Spaces(string value) => value.Replace('\u00a0', ' ').Replace('\u202f', ' ');
    [Fact]
    public void NativeFormattingAndPluralRules()
    {
        var en = new MarketplaceFormat("en-US");
        var fr = new MarketplaceFormat("fr-FR");
        var de = new MarketplaceFormat("de-DE");
        Assert.Equal("-$1,234.50", en.Money(-123450));
        Assert.Equal("1 234,50 $US", Spaces(fr.Money(123450)));
        Assert.DoesNotContain(" ", fr.Money(123450));
        Assert.DoesNotContain(" ", de.Money(123450));
        Assert.Equal("1.234,50 $", Spaces(de.Money(123450)));
        Assert.Equal("0 annonce", fr.Listings(0));
        Assert.Equal("1 000 000 d’annonces", Spaces(fr.Listings(1000000)));
        foreach (var f in new[] { en, fr, de })
        {
            Assert.Equal("5", f.Rating(499));
            Assert.Equal(f == en ? "4.3" : "4,3", f.Rating(425));
            Assert.Equal(f == en ? "4.8" : "4,8", f.Rating(475));
            Assert.Contains(f.Money(123450), f.Alert("a@b", f == en ? "1234.50" : "1234,50", "Title"));
            Assert.Equal(f.Text["invalid_email"], f.Alert("bad", "1", "Title"));
            Assert.Equal(f.Text["invalid_price"], f.Alert("a@b", "0", "Title"));
            Assert.Equal(f.Text["invalid_price"], f.Alert("a@b", "NaN", "Title"));
        }
    }
    static MarketplaceListing Row(string id, string seller, long? price) => new(id, seller, 425, 1000, "NM", "US", 2, price);
    static MarketplaceRecord Sample() => new("item_1", "<script> & Title", null, "Description",
        [new("Cards", "cards")], [], [], ["/one"], [new("Set", "<&>")], new(-123450, 1000000, 1000),
        [Row("a", "Alice", 100), Row("b", "alice", null), Row("c", "Alice", 100), Row("d", " Alice", -100)],
        Enumerable.Range(0, 7).Select(i => new MarketplaceOffer("o" + i, "Buyer", "NM", 1, null)).ToArray(),
        [new("line", "item_2", "Other", 1000)], []);

    [Fact]
    public void StableSortAndUntrimmedCaseSensitivePrefix()
    {
        Assert.Equal(["a", "c"], MarketplaceFormat.Listings(Sample(), "Alice", "desc").Select(r => r.Id));
        Assert.Equal(["a", "c", "d", "b"], MarketplaceFormat.Listings(Sample(), "", "desc").Select(r => r.Id));
        Assert.Equal(["d"], MarketplaceFormat.Listings(Sample(), " ", "asc").Select(r => r.Id));
    }

    [Fact]
    public async Task FixtureLoadsOnceAndKeepsNumericShape()
    {
        var file = Path.GetTempFileName();
        var previousSource = Environment.GetEnvironmentVariable("MARKETPLACE_SOURCE");
        var previousPath = Environment.GetEnvironmentVariable("MARKETPLACE_FIXTURE_PATH");
        try
        {
            await File.WriteAllTextAsync(file, JsonSerializer.Serialize(new Dictionary<string, MarketplaceRecord> { ["item_1"] = Sample() }, MarketplaceSource.Json), TestContext.Current.CancellationToken);
            Environment.SetEnvironmentVariable("MARKETPLACE_SOURCE", "fixture");
            Environment.SetEnvironmentVariable("MARKETPLACE_FIXTURE_PATH", file);
            using var services = new ServiceCollection().AddHttpClient().BuildServiceProvider();
            var source = new MarketplaceSource(services.GetRequiredService<IHttpClientFactory>());
            await File.WriteAllTextAsync(file, "{}", TestContext.Current.CancellationToken);
            Assert.Equal(Sample().Title, (await source.Get("item_1", cancellationToken: TestContext.Current.CancellationToken))!.Title);
            Assert.Equal(JsonSerializer.Serialize(Sample(), MarketplaceSource.Json), JsonSerializer.Serialize(await source.Get("item_1", cancellationToken: TestContext.Current.CancellationToken), MarketplaceSource.Json));
            Assert.Null(await source.Get("missing", cancellationToken: TestContext.Current.CancellationToken));
        }
        finally
        {
            Environment.SetEnvironmentVariable("MARKETPLACE_SOURCE", previousSource);
            Environment.SetEnvironmentVariable("MARKETPLACE_FIXTURE_PATH", previousPath);
            File.Delete(file);
        }
    }

    sealed class Upstream : HttpMessageHandler
    {
        public int Requests;
        public readonly System.Collections.Concurrent.ConcurrentQueue<string?> Parents = new();
        public MarketplaceRecord Record = Sample();
        public HttpStatusCode Status = HttpStatusCode.OK;
        protected override Task<HttpResponseMessage> SendAsync(HttpRequestMessage request, CancellationToken cancellationToken)
        {
            Requests++;
            Parents.Enqueue(request.Headers.TryGetValues("traceparent", out var parents) ? parents.Single() : null);
            var json = request.RequestUri!.AbsolutePath.StartsWith("/catalog/")
                ? JsonSerializer.Serialize(new CatalogRecord("record_1", "Title", "Subtitle", "Description", [], [], []), new JsonSerializerOptions { PropertyNamingPolicy = JsonNamingPolicy.CamelCase })
                : JsonSerializer.Serialize(Record, MarketplaceSource.Json);
            return Task.FromResult(new HttpResponseMessage(Status) { Content = new StringContent(json) });
        }
    }

    [Fact]
    public async Task DelayedSourceReadsRetainExplicitTraceInsteadOfAnotherOperation()
    {
        var upstream = new Upstream();
        using var app = new App(upstream);
        var source = app.Services.GetRequiredService<MarketplaceSource>();
        const string a = "00-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-aaaaaaaaaaaaaaaa-00";
        const string b = "00-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb-bbbbbbbbbbbbbbbb-00";
        var start = new TaskCompletionSource();
        async Task Delayed(string? parent)
        {
            await start.Task;
            await source.Get("late", traceParent: parent);
        }
        var delayed = Delayed(a);
        await source.Get("current", traceParent: b, cancellationToken: TestContext.Current.CancellationToken);
        start.SetResult();
        await delayed;
        await source.Get("invalid", traceParent: "bad", cancellationToken: TestContext.Current.CancellationToken);
        await source.Get("untraced", cancellationToken: TestContext.Current.CancellationToken);
        Assert.Equal(new string?[] { b, a, null, null }, upstream.Parents.ToArray());
        Assert.Equal(4, upstream.Requests);
    }
    sealed class App(Upstream upstream) : WebApplicationFactory<Program>
    {
        protected override void ConfigureWebHost(IWebHostBuilder builder) => builder.UseContentRoot(Directory.GetCurrentDirectory())
            .ConfigureTestServices(services =>
            {
                services.AddHttpClient(nameof(MarketplaceSource)).ConfigurePrimaryHttpMessageHandler(() => upstream);
                services.AddHttpClient(nameof(CatalogSource)).ConfigurePrimaryHttpMessageHandler(() => upstream);
                services.AddHttpClient(CatalogSource.JsonClient).ConfigurePrimaryHttpMessageHandler(() => upstream);
            });
    }

    [Theory]
    [InlineData("")]
    [InlineData("ftp://localhost:8080")]
    [InlineData("https://user@localhost:8080")]
    [InlineData("https://localhost:8080/")]
    [InlineData("https://localhost:8080?")]
    [InlineData("https://localhost:8080#fragment")]
    [InlineData("https://localhost:65536")]
    [InlineData("https://localhost:443")]
    public void InvalidPublicOriginIsRejected(string configured) =>
        Assert.Throws<InvalidOperationException>(() => new MarketplacePublicOrigin(configured));

    [Fact]
    public async Task PublicOriginRequiresExactEdgeOriginAndKeepsDirectFormsAndAntiforgery()
    {
        const string edge = "https://localhost:8080", direct = "http://127.0.0.1:8080";
        const string path = "/marketplace/en-US/item_1", setting = "MARKETPLACE_PUBLIC_ORIGIN";
        var previousOrigin = Environment.GetEnvironmentVariable(setting);
        var previousProfile = Environment.GetEnvironmentVariable("PROFILE");
        try
        {
            Environment.SetEnvironmentVariable(setting, edge);
            Environment.SetEnvironmentVariable("PROFILE", "matched");
            using var app = new App(new Upstream());
            using var edgeClient = app.CreateClient(new() { BaseAddress = new Uri("http://localhost:8080") });
            using var directClient = app.CreateClient(new() { BaseAddress = new Uri(direct) });
            async Task<string> Token(HttpClient client)
            {
                var page = new HtmlParser().ParseDocument(await client.GetStringAsync(path));
                return page.QuerySelector("input[name=__RequestVerificationToken]")!.GetAttribute("value")!;
            }
            async Task<HttpStatusCode> Post(HttpClient client, string token, string? origin,
                string site = "same-origin", bool forged = false, string? host = null)
            {
                using var request = new HttpRequestMessage(HttpMethod.Post, path)
                {
                    Content = new FormUrlEncodedContent(new Dictionary<string, string>
                    {
                        ["__RequestVerificationToken"] = token, ["email"] = "edge@example.test", ["target_price"] = "12.50"
                    })
                };
                if (host is not null) request.Headers.Host = host;
                if (origin is not null) request.Headers.Add("Origin", origin);
                request.Headers.Add("Sec-Fetch-Site", site);
                if (forged)
                {
                    var claimed = new Uri(origin!);
                    request.Headers.Add("Forwarded", $"proto={claimed.Scheme};host=\"{claimed.Authority}\"");
                    request.Headers.Add("X-Forwarded-Host", claimed.Authority);
                    request.Headers.Add("X-Forwarded-Proto", claimed.Scheme);
                }
                using var response = await client.SendAsync(request);
                return response.StatusCode;
            }
            var edgeToken = await Token(edgeClient);
            var directToken = await Token(directClient);
            Assert.Equal(HttpStatusCode.OK, await Post(edgeClient, edgeToken, edge));
            Assert.Equal(HttpStatusCode.OK, await Post(directClient, directToken, direct));
            foreach (var origin in new[] { "http://localhost:8080", "https://localhost:8081", "https://wrong.test:8080" })
                Assert.Equal(HttpStatusCode.Forbidden, await Post(edgeClient, edgeToken, origin, forged: true));
            Assert.Equal(HttpStatusCode.Forbidden, await Post(directClient, directToken, edge, forged: true));
            Assert.Equal(HttpStatusCode.Forbidden, await Post(edgeClient, edgeToken, edge, site: "cross-site"));
            Assert.Equal(HttpStatusCode.Forbidden, await Post(edgeClient, edgeToken, null));
            Assert.Equal(HttpStatusCode.BadRequest, await Post(edgeClient, "", edge));
            Assert.Equal(HttpStatusCode.BadRequest, await Post(edgeClient, edgeToken, edge, host: "unrecognized.invalid"));
            foreach (var client in new[] { edgeClient, directClient })
            {
                using var rows = JsonDocument.Parse(await client.GetStringAsync("/api/alerts", TestContext.Current.CancellationToken));
                Assert.Equal(1, rows.RootElement.GetArrayLength());
            }
        }
        finally
        {
            Environment.SetEnvironmentVariable(setting, previousOrigin);
            Environment.SetEnvironmentVariable("PROFILE", previousProfile);
        }
    }

    [Fact]
    public async Task AcceptedFormsPersistWithIsolatedReadbackAndConcurrentAppends()
    {
        var upstream = new Upstream();
        using var app = new App(upstream);
        using var client = app.CreateClient(new() { AllowAutoRedirect = false, BaseAddress = new Uri("https://localhost") });
        using var other = app.CreateClient(new() { AllowAutoRedirect = false, BaseAddress = new Uri("https://localhost") });
        var parser = new HtmlParser();
        var concurrent = false;
        async Task<JsonElement> Read(HttpClient browser)
        {
            var beforeRead = upstream.Requests;
            using var response = await browser.GetAsync("/api/alerts");
            Assert.Equal(HttpStatusCode.OK, response.StatusCode);
            Assert.Equal("no-store", response.Headers.CacheControl?.ToString());
            Assert.False(response.Headers.Contains("Set-Cookie"));
            // Other concurrent requests can fetch records; no single-threaded read may do so.
            if (!concurrent) Assert.Equal(beforeRead, upstream.Requests);
            return JsonDocument.Parse(await response.Content.ReadAsStringAsync()).RootElement.Clone();
        }
        async Task<string> Token(HttpClient browser, string locale)
        {
            var doc = parser.ParseDocument(await browser.GetStringAsync($"/marketplace/{locale}/item_1"));
            return doc.QuerySelector("input[name=__RequestVerificationToken]")!.GetAttribute("value")!;
        }
        Task<HttpResponseMessage> Post(HttpClient browser, string locale, string token, string email, string price, string id = "item_1", string? origin = null, string? site = null)
        {
            var request = new HttpRequestMessage(HttpMethod.Post, $"/marketplace/{locale}/{id}")
            {
                Content = new FormUrlEncodedContent(new Dictionary<string, string>
                {
                    ["__RequestVerificationToken"] = token, ["email"] = email, ["target_price"] = price
                })
            };
            if (origin is not null) request.Headers.Add("Origin", origin);
            if (site is not null) request.Headers.Add("Sec-Fetch-Site", site);
            return browser.SendAsync(request);
        }
        Assert.Empty((await Read(client)).EnumerateArray());
        const string chosen = "0000000000000000000000000000000000000000000000000000000000000000";
        client.DefaultRequestHeaders.Add("Cookie", "marketplace-alerts=" + chosen);
        Assert.Empty((await Read(client)).EnumerateArray());
        var invalidKey = await Token(client, "en-US");
        using var invalidFresh = await Post(client, "en-US", invalidKey, "bad", "1");
        Assert.Equal(HttpStatusCode.OK, invalidFresh.StatusCode);
        Assert.DoesNotContain(invalidFresh.Headers.TryGetValues("Set-Cookie", out var cookies) ? cookies : [],
            cookie => cookie.StartsWith("marketplace-alerts="));
        Assert.Empty((await Read(client)).EnumerateArray());
        var expected = new List<object>();
        foreach (var locale in new[] { "en-US", "fr-FR", "de-DE" })
        {
            var token = await Token(client, locale);
            var email = locale + "@example.test";
            using var accepted = await Post(client, locale, token, email, locale == "en-US" ? "1234.50" : "1234,50");
            Assert.Equal(HttpStatusCode.OK, accepted.StatusCode);
            if (expected.Count == 0)
            {
                var cookie = Assert.Single(accepted.Headers.GetValues("Set-Cookie"), value => value.StartsWith("marketplace-alerts="));
                Assert.Contains("httponly", cookie.ToLowerInvariant());
                Assert.Contains("secure", cookie.ToLowerInvariant());
                Assert.Contains("samesite=lax", cookie.ToLowerInvariant());
                Assert.DoesNotContain("=" + chosen, cookie);
                client.DefaultRequestHeaders.Remove("Cookie");
            }
            expected.Add(new { item_id = "item_1", email, target_minor = 123450 });
            Assert.Equal(JsonSerializer.Serialize(expected), (await Read(client)).GetRawText());
            foreach (var (badEmail, badPrice) in new[] { ("", ""), ("bad", "1"), (email, "0"), (email, "NaN") })
            {
                using var invalid = await Post(client, locale, token, badEmail, badPrice);
                Assert.Equal(HttpStatusCode.OK, invalid.StatusCode);
                Assert.Equal(JsonSerializer.Serialize(expected), (await Read(client)).GetRawText());
            }
        }
        var key = await Token(client, "en-US");
        using var noToken = await Post(client, "en-US", "", "reject@example.test", "1");
        Assert.Equal(HttpStatusCode.BadRequest, noToken.StatusCode);
        using var crossSite = await Post(client, "en-US", key, "reject@example.test", "1", origin: "https://attacker.test");
        Assert.Equal(HttpStatusCode.Forbidden, crossSite.StatusCode);
        using var fetchSite = await Post(client, "en-US", key, "reject@example.test", "1", site: "cross-site");
        Assert.Equal(HttpStatusCode.Forbidden, fetchSite.StatusCode);
        upstream.Status = HttpStatusCode.NotFound;
        using var missing = await Post(client, "en-US", key, "reject@example.test", "1", "missing");
        Assert.Equal(HttpStatusCode.NotFound, missing.StatusCode);
        upstream.Status = HttpStatusCode.OK;
        Assert.Equal(JsonSerializer.Serialize(expected), (await Read(client)).GetRawText());
        Assert.Empty((await Read(other)).EnumerateArray());
        var otherKey = await Token(other, "en-US");
        using var otherPost = await Post(other, "en-US", otherKey, "other@example.test", "2");
        Assert.Equal(HttpStatusCode.OK, otherPost.StatusCode);
        Assert.Equal(1, (await Read(other)).GetArrayLength());
        var emails = Enumerable.Range(0, 24).Select(i => $"concurrent-{i}@example.test").ToArray();
        concurrent = true;
        await Task.WhenAll(emails.Select(async email =>
        {
            using var response = await Post(client, "en-US", key, email, "3.25");
            Assert.Equal(HttpStatusCode.OK, response.StatusCode);
            var snapshot = (await Read(client)).EnumerateArray().ToArray();
            Assert.Equal(snapshot.Length, snapshot.Select(row => row.GetProperty("email").GetString()).Distinct().Count());
            Assert.All(snapshot.Skip(expected.Count), row => Assert.Equal(325, row.GetProperty("target_minor").GetInt64()));
        }));
        concurrent = false;
        var rows = await Read(client);
        Assert.Equal(expected.Count + emails.Length, rows.GetArrayLength());
        Assert.Equal(emails.Order(), rows.EnumerateArray().Skip(expected.Count).Select(row => row.GetProperty("email").GetString()).Order());
        Assert.Equal(rows.GetRawText(), (await Read(client)).GetRawText());
        for (var count = 1; count <= 2; count++)
        {
            using var repeated = await Post(client, "en-US", key, "repeat@example.test", "4");
            Assert.Equal(HttpStatusCode.OK, repeated.StatusCode);
            var after = await Read(client);
            Assert.Equal(rows.GetArrayLength() + count, after.GetArrayLength());
            Assert.Equal("repeat@example.test", after.EnumerateArray().Last().GetProperty("email").GetString());
            Assert.Equal(400, after.EnumerateArray().Last().GetProperty("target_minor").GetInt64());
        }
        using var largest = await Post(client, "en-US", key, "large@example.test", decimal.MaxValue.ToString(System.Globalization.CultureInfo.InvariantCulture));
        Assert.Equal(HttpStatusCode.OK, largest.StatusCode);
        var largestRow = (await Read(client)).EnumerateArray().Last();
        Assert.Equal("large@example.test", largestRow.GetProperty("email").GetString());
        Assert.Equal("7922816251426433759354395033500", largestRow.GetProperty("target_minor").GetRawText());
        Assert.Equal(1, (await Read(other)).GetArrayLength());
    }

    [Fact]
    public async Task FailedRenderingAndUpstreamErrorsDoNotAppendAcceptedForms()
    {
        var upstream = new Upstream();
        using var app = new App(upstream);
        using var client = app.CreateClient(new() { AllowAutoRedirect = false, BaseAddress = new Uri("https://localhost") });
        var document = new HtmlParser().ParseDocument(await client.GetStringAsync("/marketplace/en-US/item_1", TestContext.Current.CancellationToken));
        var token = document.QuerySelector("input[name=__RequestVerificationToken]")!.GetAttribute("value")!;
        Task<HttpResponseMessage> Post() => client.PostAsync("/marketplace/en-US/item_1", new FormUrlEncodedContent(new Dictionary<string, string>
        {
            ["__RequestVerificationToken"] = token, ["email"] = "render@example.test", ["target_price"] = "12.50"
        }));
        using var accepted = await Post();
        Assert.Equal(HttpStatusCode.OK, accepted.StatusCode);
        var before = await client.GetStringAsync("/api/alerts", TestContext.Current.CancellationToken);
        Assert.Equal(1, JsonDocument.Parse(before).RootElement.GetArrayLength());
        foreach (var broken in new[]
        {
            Sample() with { Fields = [null!] },
            Sample() with { Fields = null! },
            Sample() with { Listings = [null!] },
            Sample() with { Categories = [null!] }
        })
        {
            upstream.Record = broken;
            try
            {
                using var failed = await Post();
                Assert.Equal(HttpStatusCode.InternalServerError, failed.StatusCode);
            }
            // The default profile has no page exception handler; TestServer propagates it.
            catch (NullReferenceException) { }
            Assert.Equal(before, await client.GetStringAsync("/api/alerts", TestContext.Current.CancellationToken));
        }
        upstream.Record = Sample();
        upstream.Status = HttpStatusCode.ServiceUnavailable;
        try
        {
            using var failed = await Post();
            Assert.Equal(HttpStatusCode.InternalServerError, failed.StatusCode);
        }
        catch (HttpRequestException) { }
        Assert.Equal(before, await client.GetStringAsync("/api/alerts", TestContext.Current.CancellationToken));
        upstream.Status = HttpStatusCode.OK;
        using var recovered = await Post();
        Assert.Equal(HttpStatusCode.OK, recovered.StatusCode);
        Assert.Equal(2, JsonDocument.Parse(await client.GetStringAsync("/api/alerts", TestContext.Current.CancellationToken)).RootElement.GetArrayLength());
    }

    [Theory]
    [InlineData("/api/catalog/record_1")]
    [InlineData("/api/marketplace/item_1")]
    public async Task JsonErrorsAndHeadDoNotDependOnMatchedProfile(string path)
    {
        var upstream = new Upstream();
        using var app = new App(upstream);
        using var client = app.CreateClient(new() { AllowAutoRedirect = false });
        using var head = await client.SendAsync(new HttpRequestMessage(HttpMethod.Head, path), TestContext.Current.CancellationToken);
        Assert.Equal(HttpStatusCode.OK, head.StatusCode);
        Assert.Equal("application/json", head.Content.Headers.ContentType?.MediaType);
        using var wrongMethod = await client.PostAsync(path, new StringContent(""), TestContext.Current.CancellationToken);
        Assert.Equal(HttpStatusCode.MethodNotAllowed, wrongMethod.StatusCode);
        Assert.Contains("HEAD", wrongMethod.Content.Headers.Allow);
        Assert.Equal("application/problem+json", wrongMethod.Content.Headers.ContentType?.MediaType);
        Assert.Equal(405, JsonDocument.Parse(await wrongMethod.Content.ReadAsStringAsync(TestContext.Current.CancellationToken)).RootElement.GetProperty("status").GetInt32());
        upstream.Status = HttpStatusCode.NotFound;
        using var missing = await client.GetAsync(path, TestContext.Current.CancellationToken);
        Assert.Equal(HttpStatusCode.NotFound, missing.StatusCode);
        Assert.Equal("application/problem+json", missing.Content.Headers.ContentType?.MediaType);
        Assert.Equal(404, JsonDocument.Parse(await missing.Content.ReadAsStringAsync(TestContext.Current.CancellationToken)).RootElement.GetProperty("status").GetInt32());
        upstream.Status = HttpStatusCode.ServiceUnavailable;
        using var failed = await client.GetAsync(path, TestContext.Current.CancellationToken);
        Assert.Equal(HttpStatusCode.InternalServerError, failed.StatusCode);
        Assert.Equal("application/problem+json", failed.Content.Headers.ContentType?.MediaType);
        Assert.Equal(500, JsonDocument.Parse(await failed.Content.ReadAsStringAsync(TestContext.Current.CancellationToken)).RootElement.GetProperty("status").GetInt32());
    }

    [Theory]
    [InlineData("/api/catalog/record_1", "redirect")]
    [InlineData("/api/marketplace/item_1", "redirect")]
    [InlineData("/api/catalog/record_1", "eof")]
    [InlineData("/api/marketplace/item_1", "eof")]
    [InlineData("/api/catalog/record_1", "missing")]
    [InlineData("/api/marketplace/item_1", "missing")]
    [InlineData("/api/catalog/record_1", "unavailable")]
    [InlineData("/api/marketplace/item_1", "unavailable")]
    [InlineData("/api/catalog/record_1", "short-missing")]
    [InlineData("/api/marketplace/item_1", "short-missing")]
    [InlineData("/api/catalog/record_1", "short-success")]
    [InlineData("/api/marketplace/item_1", "short-success")]
    [InlineData("/api/catalog/record_1", "unterminated-missing")]
    [InlineData("/api/marketplace/item_1", "unterminated-missing")]
    [InlineData("/api/catalog/record_1", "reuse")]
    [InlineData("/api/marketplace/item_1", "reuse")]
    [InlineData("/api/catalog/record_1", "reuse-eof")]
    [InlineData("/api/marketplace/item_1", "reuse-eof")]
    [InlineData("/api/catalog/record_1", "cancel")]
    public async Task NativeJsonKeepsOneReadPerGet(string path, string mode)
    {
        using var listener = new TcpListener(IPAddress.Loopback, 0);
        listener.Start();
        using var stop = CancellationTokenSource.CreateLinkedTokenSource(TestContext.Current.CancellationToken);
        stop.CancelAfter(TimeSpan.FromSeconds(15));
        var seen = new List<(string Line, int Socket)>();
        var received = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        var closed = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
        var body = path.StartsWith("/api/catalog/")
            ? """{"id":"record_1","title":"Title","subtitle":"Subtitle","description":"Description","tags":[],"fields":[],"related":[]}"""
            : JsonSerializer.Serialize(Sample(), MarketplaceSource.Json);
        async Task Serve()
        {
            try
            {
                for (int socket = 1; !stop.IsCancellationRequested; socket++)
                {
                    using var connection = await listener.AcceptTcpClientAsync(stop.Token);
                    using var stream = connection.GetStream();
                    using var reader = new StreamReader(stream, Encoding.ASCII, leaveOpen: true);
                    while (await reader.ReadLineAsync(stop.Token) is { } start)
                    {
                        while (!string.IsNullOrEmpty(await reader.ReadLineAsync(stop.Token))) { }
                        seen.Add((start, socket));
                        if (mode == "cancel")
                        {
                            received.TrySetResult();
                            closed.TrySetResult(await reader.ReadLineAsync(stop.Token) is null);
                            break;
                        }
                        // Close after receiving the full GET, on either a fresh or a reused socket.
                        if ((mode, seen.Count) is ("eof", 1) or ("reuse-eof", 2)) break;
                        var reply = (mode, seen.Count) switch
                        {
                            ("reuse", _) or ("reuse-eof", 1) => $"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {Encoding.UTF8.GetByteCount(body)}\r\n\r\n{body}",
                            ("short-success", 1) => $"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {Encoding.UTF8.GetByteCount(body) + 1}\r\nConnection: close\r\n\r\n{body}",
                            ("redirect", 1) => "HTTP/1.1 302 Found\r\nLocation: /unexpected-retry\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                            ("missing", 1) => "HTTP/1.1 404 Not Found\r\nContent-Length: 4\r\nConnection: close\r\n\r\ngone",
                            ("short-missing", 1) => "HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\ngone",
                            ("unterminated-missing", 1) => "HTTP/1.1 404 Not Found\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n4\r\ngone\r\n",
                            _ => "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 4\r\nConnection: close\r\n\r\nwait"
                        };
                        await stream.WriteAsync(Encoding.UTF8.GetBytes(reply), stop.Token);
                        if (mode != "reuse" && (mode, seen.Count) != ("reuse-eof", 1)) break;
                    }
                }
            }
            catch (OperationCanceledException) when (stop.IsCancellationRequested) { }
        }
        var server = Serve();
        var previous = Environment.GetEnvironmentVariable("API_BASE");
        try
        {
            Environment.SetEnvironmentVariable("API_BASE", $"http://127.0.0.1:{((IPEndPoint)listener.LocalEndpoint).Port}");
            using var app = new WebApplicationFactory<Program>().WithWebHostBuilder(
                builder => builder.UseContentRoot(Directory.GetCurrentDirectory()));
            using var client = app.CreateClient();
            if (mode == "cancel")
            {
                using var caller = CancellationTokenSource.CreateLinkedTokenSource(stop.Token);
                var pending = client.GetAsync(path, caller.Token);
                await received.Task.WaitAsync(stop.Token);
                await caller.CancelAsync();
                await Assert.ThrowsAnyAsync<OperationCanceledException>(() => pending);
                Assert.True(await closed.Task.WaitAsync(TimeSpan.FromSeconds(3), stop.Token),
                    "caller cancellation must close the stalled upstream socket");
            }
            else
            {
                using var response = await client.GetAsync(path, stop.Token);
                var expectedStatus = mode switch
                {
                    "reuse" or "reuse-eof" => HttpStatusCode.OK,
                    "missing" => HttpStatusCode.NotFound,
                    _ => HttpStatusCode.InternalServerError
                };
                Assert.Equal(expectedStatus, response.StatusCode);
                if (expectedStatus != HttpStatusCode.OK)
                {
                    Assert.Equal("application/problem+json", response.Content.Headers.ContentType?.MediaType);
                    using var problem = JsonDocument.Parse(await response.Content.ReadAsStringAsync(stop.Token));
                    Assert.Equal((int)expectedStatus, problem.RootElement.GetProperty("status").GetInt32());
                }
                if (mode is "reuse" or "reuse-eof")
                {
                    using var next = await client.GetAsync(path, stop.Token);
                    Assert.Equal(mode == "reuse" ? HttpStatusCode.OK : HttpStatusCode.InternalServerError, next.StatusCode);
                }
            }
        }
        finally
        {
            Environment.SetEnvironmentVariable("API_BASE", previous);
            await stop.CancelAsync();
            await server;
        }
        var expected = path.Replace("/api/catalog/", "/catalog/records/").Replace("/api/marketplace/", "/marketplace/records/");
        var first = ($"GET {expected} HTTP/1.1", 1);
        Assert.Equal(mode is "reuse" or "reuse-eof" ? new[] { first, first } : new[] { first }, seen);
    }

    [Theory]
    [InlineData("catalog", "headers", false)]
    [InlineData("catalog", "ok-body", false)]
    [InlineData("marketplace", "headers", false)]
    [InlineData("marketplace", "ok-body", false)]
    [InlineData("marketplace", "missing-body", false)]
    [InlineData("marketplace", "missing-body", true)]
    public async Task NativeJsonSettlesLocalTransportBeforeAnswering(string kind, string stall, bool deadline)
    {
        var token = TestContext.Current.CancellationToken;
        using var stop = CancellationTokenSource.CreateLinkedTokenSource(token);
        stop.CancelAfter(TimeSpan.FromSeconds(25));
        using var caller = CancellationTokenSource.CreateLinkedTokenSource(stop.Token);
        using var listener = new TcpListener(IPAddress.Loopback, 0);
        listener.Start();
        var status = stall == "missing-body" ? "404 Not Found" : "200 OK";
        var prefix = stall == "headers" ? [] : Encoding.ASCII.GetBytes(
            $"HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: 64\r\n\r\n{{\"id\":");
        var id = kind == "catalog" ? "record_1" : "item_1";
        var reading = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        ObservedConnection? transport = null;
        var connections = 0;
        var terminal = new ObserveTerminal(() => transport is { Settled: true });
        var clientName = kind == "catalog" ? CatalogSource.JsonClient : nameof(MarketplaceSource);
        using var app = new WebApplicationFactory<Program>().WithWebHostBuilder(builder => builder
            .UseContentRoot(Directory.GetCurrentDirectory())
            .ConfigureTestServices(services =>
            {
                services.AddSingleton<IStartupFilter>(terminal);
                services.AddHttpClient(clientName, client => client.BaseAddress = new Uri($"http://{listener.LocalEndpoint}"))
                    .ConfigurePrimaryHttpMessageHandler((handler, _) =>
                    {
                        ((SocketsHttpHandler)handler).ConnectCallback = async (context, cancel) =>
                        {
                            Interlocked.Increment(ref connections);
                            var socket = new Socket(SocketType.Stream, ProtocolType.Tcp);
                            try
                            {
                                await socket.ConnectAsync(context.DnsEndPoint, cancel);
                                return transport = new ObservedConnection(socket, prefix.Length, reading);
                            }
                            catch { socket.Dispose(); throw; }
                        };
                    });
            }));
        using var client = app.CreateClient();
        var pending = client.GetAsync($"/api/{kind}/{id}", caller.Token);
        try
        {
            using var peer = await listener.AcceptTcpClientAsync(stop.Token);
            using var stream = peer.GetStream();
            using var reader = new StreamReader(stream, Encoding.ASCII, leaveOpen: true);
            Assert.Equal($"GET /{kind}/records/{id} HTTP/1.1", await reader.ReadLineAsync(stop.Token));
            while (await reader.ReadLineAsync(stop.Token) is { Length: > 0 }) { }
            if (prefix.Length != 0) await stream.WriteAsync(prefix, stop.Token);
            // Keep the peer open. The witness is the local read, not when the peer observes FIN.
            Assert.Same(reading.Task, await Task.WhenAny(reading.Task, pending).WaitAsync(stop.Token));
            if (deadline)
            {
                using var response = await pending.WaitAsync(stop.Token);
                Assert.Equal(HttpStatusCode.GatewayTimeout, response.StatusCode);
                Assert.True(await terminal.ResponseStarting.Task.WaitAsync(stop.Token), "gateway answer started before local transport settled");
            }
            else
            {
                await caller.CancelAsync();
                await Assert.ThrowsAnyAsync<OperationCanceledException>(() => pending);
            }
            Assert.True(await terminal.RequestEnded.Task.WaitAsync(stop.Token), "app finished before local transport settled");
            Assert.Equal(1, connections);
        }
        finally
        {
            await caller.CancelAsync();
            try { (await pending.WaitAsync(stop.Token)).Dispose(); }
            catch (OperationCanceledException) when (caller.IsCancellationRequested) { }
        }
    }

    sealed class ObservedConnection(Socket socket, int prefixBytes, TaskCompletionSource reading)
        : NetworkStream(socket, ownsSocket: true)
    {
        int received, active;
        volatile bool disposed;
        public bool Settled => disposed && Volatile.Read(ref active) == 0;

        public override async ValueTask<int> ReadAsync(Memory<byte> buffer, CancellationToken cancellationToken = default)
        {
            Interlocked.Increment(ref active);
            try
            {
                var read = base.ReadAsync(buffer, cancellationToken);
                if (received >= prefixBytes && !read.IsCompleted) reading.TrySetResult();
                var count = await read;
                received += count;
                return count;
            }
            finally { Interlocked.Decrement(ref active); }
        }

        protected override void Dispose(bool disposing)
        {
            base.Dispose(disposing);
            if (disposing) disposed = true;
        }
    }

    sealed class ObserveTerminal(Func<bool> settled) : IStartupFilter
    {
        public TaskCompletionSource<bool> ResponseStarting { get; } = new(TaskCreationOptions.RunContinuationsAsynchronously);
        public TaskCompletionSource<bool> RequestEnded { get; } = new(TaskCreationOptions.RunContinuationsAsynchronously);

        public Action<IApplicationBuilder> Configure(Action<IApplicationBuilder> configure) => app =>
        {
            app.Use(next => async context =>
            {
                context.Response.OnStarting(() => { ResponseStarting.TrySetResult(settled()); return Task.CompletedTask; });
                try { await next(context); }
                finally { RequestEnded.TrySetResult(settled()); }
            });
            configure(app);
        };
    }

    [Theory]
    [InlineData("/api/catalog/missing", "application/json", "application/problem+json")]
    [InlineData("/api/catalog/missing", "application/problem+json", "application/problem+json")]
    [InlineData("/api/catalog/missing", "text/html", "text/plain")]
    [InlineData("/api/marketplace/missing", "application/json", "application/problem+json")]
    [InlineData("/api/marketplace/missing", "application/problem+json", "application/problem+json")]
    [InlineData("/api/marketplace/missing", "text/html", "text/plain")]
    public async Task JsonErrorsRetainNativeContentNegotiation(string path, string accept, string mediaType)
    {
        using var app = new App(new Upstream { Status = HttpStatusCode.NotFound });
        using var client = app.CreateClient(new() { AllowAutoRedirect = false });
        using var request = new HttpRequestMessage(HttpMethod.Get, path);
        request.Headers.Accept.ParseAdd(accept);
        using var response = await client.SendAsync(request, TestContext.Current.CancellationToken);
        Assert.Equal(HttpStatusCode.NotFound, response.StatusCode);
        Assert.Equal(mediaType, response.Content.Headers.ContentType?.MediaType);
        if (mediaType == "application/problem+json")
            Assert.Equal(404, JsonDocument.Parse(await response.Content.ReadAsStringAsync(TestContext.Current.CancellationToken)).RootElement.GetProperty("status").GetInt32());
    }

    [Fact]
    public async Task NativeRazorFormsJsonAndUncachedSource()
    {
        var upstream = new Upstream();
        using var app = new App(upstream);
        using var client = app.CreateClient(new() { AllowAutoRedirect = false });
        var parser = new HtmlParser();
        var html = await client.GetStringAsync("/marketplace/fr-FR/item_1", TestContext.Current.CancellationToken);
        var doc = parser.ParseDocument(html);
        Assert.Equal("fr-FR", doc.DocumentElement.GetAttribute("lang"));
        Assert.Equal("<script> & Title", doc.QuerySelector("article h1")!.TextContent);
        Assert.Equal(5, doc.QuerySelectorAll("[data-offer-id]").Length);
        Assert.Equal("1 000 000 d’annonces", Spaces(doc.QuerySelectorAll(".marketplace__summary > span")[1].TextContent));
        Assert.NotNull(doc.QuerySelector(".marketplace__more"));
        Assert.Equal(1, upstream.Requests);
        var form = doc.QuerySelector(".marketplace__alert form")!;
        var token = form.QuerySelector("input[name=__RequestVerificationToken]")!.GetAttribute("value")!;
        using var response = await client.PostAsync(form.GetAttribute("action"), new FormUrlEncodedContent(new Dictionary<string, string>
        {
            ["__RequestVerificationToken"] = token, ["email"] = "a@b", ["target_price"] = "1234,50"
        }), TestContext.Current.CancellationToken);
        Assert.Equal(HttpStatusCode.OK, response.StatusCode);
        var post = parser.ParseDocument(await response.Content.ReadAsStringAsync(TestContext.Current.CancellationToken));
        Assert.Contains("1 234,50 $US", Spaces(post.QuerySelector(".marketplace__message")!.TextContent));
        Assert.Equal(2, upstream.Requests);
        using var rejected = await client.PostAsync("/marketplace/fr-FR/item_1", new FormUrlEncodedContent(new Dictionary<string, string>()), TestContext.Current.CancellationToken);
        Assert.Equal(HttpStatusCode.BadRequest, rejected.StatusCode);
        upstream.Record = Sample() with { Title = "Fresh title" };
        var json = await client.GetStringAsync("/api/marketplace/item_1", TestContext.Current.CancellationToken);
        Assert.Equal("Fresh title", JsonDocument.Parse(json).RootElement.GetProperty("title").GetString());
        Assert.Contains("\"price_minor\":null", json);
        Assert.Contains("\"lowest_minor\":-123450", json);
        Assert.Equal(3, upstream.Requests);
        Assert.Equal(HttpStatusCode.BadRequest, (await client.GetAsync("/marketplace/es-ES/item_1", TestContext.Current.CancellationToken)).StatusCode);
        upstream.Status = HttpStatusCode.NotFound;
        Assert.Equal(HttpStatusCode.NotFound, (await client.GetAsync("/marketplace/en-US/missing", TestContext.Current.CancellationToken)).StatusCode);
        Assert.Equal(HttpStatusCode.NotFound, (await client.GetAsync("/api/marketplace/missing", TestContext.Current.CancellationToken)).StatusCode);
        upstream.Status = HttpStatusCode.ServiceUnavailable;
        Assert.Equal(HttpStatusCode.InternalServerError, (await client.GetAsync("/api/marketplace/item_1", TestContext.Current.CancellationToken)).StatusCode);
    }
}
