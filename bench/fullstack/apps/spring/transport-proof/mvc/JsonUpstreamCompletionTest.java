package bench.itempage;

import static org.junit.jupiter.api.Assertions.*;

import java.io.BufferedReader;
import java.io.ByteArrayOutputStream;
import java.io.InputStreamReader;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Proxy;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.SocketAddress;
import java.net.SocketException;
import java.net.SocketTimeoutException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.HttpTimeoutException;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.zip.DeflaterOutputStream;
import java.util.zip.GZIPOutputStream;
import org.apache.hc.client5.http.impl.io.ManagedHttpClientConnectionFactory;
import org.apache.hc.client5.http.io.ManagedHttpClientConnection;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.Timeout;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.EnumSource;
import org.junit.jupiter.params.provider.ValueSource;
import org.springframework.boot.autoconfigure.EnableAutoConfiguration;
import org.springframework.boot.builder.SpringApplicationBuilder;
import org.springframework.boot.web.server.context.WebServerApplicationContext;
import org.springframework.context.ConfigurableApplicationContext;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.context.annotation.Import;
import org.springframework.web.client.ResourceAccessException;
import tools.jackson.databind.ObjectMapper;

@Timeout(30)
class JsonUpstreamCompletionTest {
    private static ServerSocket upstream;
    private static String sourceBase;
    private static ConfigurableApplicationContext context;
    private static String appBase;
    private static ObjectMapper json;
    private static HttpClient caller;

    @Configuration(proxyBeanMethods = false)
    @EnableAutoConfiguration
    @Import({CatalogController.class, MarketplaceController.class, RecordJsonErrors.class})
    static class TestApplication {
        @Bean CatalogSource catalogSource(ObjectMapper mapper) {
            return new CatalogSource(mapper, sourceBase, null, new JsonRecordRead(CloseGate::connection));
        }
        @Bean MarketplaceSource marketplaceSource(ObjectMapper mapper) {
            return new MarketplaceSource(mapper, sourceBase, null, null, new JsonRecordRead(CloseGate::connection));
        }
    }

    @BeforeAll static void start() throws Exception {
        upstream = new ServerSocket(0, 8, InetAddress.ofLiteral("127.0.0.1"));
        upstream.setSoTimeout(5000);
        sourceBase = "http://127.0.0.1:" + upstream.getLocalPort();
        context = new SpringApplicationBuilder(TestApplication.class)
                .run("--server.address=127.0.0.1", "--server.port=0", "--spring.lifecycle.timeout-per-shutdown-phase=2s");
        appBase = "http://127.0.0.1:" + ((WebServerApplicationContext) context).getWebServer().getPort();
        json = context.getBean(ObjectMapper.class);
        caller = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
    }

    @AfterAll static void stop() throws Exception {
        if (upstream != null) upstream.close();
        if (caller != null) caller.close();
        if (context != null) context.close();
    }

    enum Reply {
        OK, GZIP_OK, DEFLATE_OK, MISSING, CHUNKED_404, OTHER_STATUS, TRUNCATED_OK, TRUNCATED_404, TRUNCATED_CHUNKED_404,
        STALLED_OK, STALLED_404, HELD_HEADERS, NO_HEADERS, REDIRECT, MALFORMED_JSON
    }

    @ParameterizedTest(name = "{0}")
    @EnumSource(Reply.class)
    void catalog(Reply reply) throws Exception {
        var record = new CatalogRecord("record_1", "Title", "Subtitle", "Description", List.of(), List.of(), List.of());
        observe(reply, "catalog", "record_1", record);
    }

    @ParameterizedTest(name = "{0}")
    @EnumSource(Reply.class)
    void marketplace(Reply reply) throws Exception {
        observe(reply, "marketplace", "item_1", MarketplaceTest.sample());
    }

    @Test
    void headerFailureWaitsForItsOwnCloseOnly() throws Exception {
        String route = appBase + "/api/catalog/";
        var other = caller.sendAsync(HttpRequest.newBuilder(URI.create(route + "record_2"))
                .timeout(Duration.ofSeconds(18)).build(), HttpResponse.BodyHandlers.ofString());
        try (var otherPeer = upstream.accept(); var otherClose = new CloseGate(otherPeer)) {
            otherPeer.setSoTimeout(3000);
            var otherRequest = readRequest(otherPeer, "/catalog/records/record_2");
            var started = new CountDownLatch(1);
            var first = caller.sendAsync(HttpRequest.newBuilder(URI.create(route + "record_1"))
                    .timeout(Duration.ofSeconds(18)).build(), info -> {
                        started.countDown();
                        return HttpResponse.BodySubscribers.ofString(StandardCharsets.UTF_8);
                    });
            try (var firstPeer = upstream.accept(); var firstClose = new CloseGate(firstPeer)) {
                firstPeer.setSoTimeout(3000);
                var firstRequest = readRequest(firstPeer, "/catalog/records/record_1");
                otherPeer.shutdownOutput();
                assertTrue(otherClose.entered.await(3, TimeUnit.SECONDS), "B is holding its receive task");
                firstPeer.shutdownOutput();
                assertTrue(firstClose.entered.await(3, TimeUnit.SECONDS), "A reached its own close");
                assertFalse(started.await(250, TimeUnit.MILLISECONDS), "A must wait for its own close");
                firstClose.resume.countDown();
                assertPeerClosed(firstRequest);
                assertEquals(500, first.get(2, TimeUnit.SECONDS).statusCode(), "A must not wait for B's receive task");
                assertFalse(other.isDone(), "B is still holding its close");
                assertEquals(1, otherClose.resume.getCount(), "B has not been released");
            } finally {
                otherClose.resume.countDown();
            }
            assertPeerClosed(otherRequest);
            assertEquals(500, other.get(3, TimeUnit.SECONDS).statusCode());
        }
        assertNoConnection(upstream, "neither header failure retries");
    }

    private void observe(Reply reply, String route, String id, Object record) throws Exception {
        int status = switch (reply) {
            case OK, GZIP_OK, DEFLATE_OK, TRUNCATED_OK, STALLED_OK, MALFORMED_JSON -> 200;
            case MISSING, CHUNKED_404, TRUNCATED_404, TRUNCATED_CHUNKED_404, STALLED_404 -> 404;
            case REDIRECT -> 302;
            case OTHER_STATUS -> 503;
            case HELD_HEADERS, NO_HEADERS -> 0;
        };
        int expected = switch (reply) {
            case OK, GZIP_OK, DEFLATE_OK -> 200;
            case MISSING, CHUNKED_404 -> 404;
            case HELD_HEADERS -> route.equals("marketplace") ? 504 : 500;
            default -> 500;
        };
        boolean stalled = reply == Reply.STALLED_OK || reply == Reply.STALLED_404 || reply == Reply.HELD_HEADERS;
        boolean checkClose = stalled || reply == Reply.NO_HEADERS
                || reply == Reply.TRUNCATED_404 || reply == Reply.TRUNCATED_CHUNKED_404;
        long start = System.nanoTime();
        var started = new CountDownLatch(1);
        var response = caller.sendAsync(HttpRequest.newBuilder(URI.create(appBase + "/api/" + route + "/" + id))
                .timeout(Duration.ofSeconds(18)).build(), info -> {
                    started.countDown();
                    return HttpResponse.BodySubscribers.ofString(StandardCharsets.UTF_8);
                });
        try (var exchange = upstream.accept(); var close = checkClose ? new CloseGate(exchange) : null;
             var redirect = reply == Reply.REDIRECT ? new ServerSocket(0, 1, upstream.getInetAddress()) : null) {
            exchange.setSoTimeout(5000);
            var request = readRequest(exchange, "/" + route + "/records/" + id);

            if (reply == Reply.NO_HEADERS) {
                exchange.shutdownOutput();
            } else if (reply == Reply.CHUNKED_404 || reply == Reply.TRUNCATED_CHUNKED_404) {
                var output = exchange.getOutputStream();
                output.write(("HTTP/1.1 404 Test\r\nContent-Type: application/json\r\nConnection: close\r\nTransfer-Encoding: chunked"
                        + "\r\n\r\n4\r\nmiss\r\n").getBytes(StandardCharsets.US_ASCII));
                output.flush();
                if (reply == Reply.CHUNKED_404) {
                    assertThrows(TimeoutException.class, () -> response.get(250, TimeUnit.MILLISECONDS));
                    output.write("0\r\n\r\n".getBytes(StandardCharsets.US_ASCII));
                    output.flush();
                } else {
                    exchange.shutdownOutput();
                }
            } else if (reply != Reply.HELD_HEADERS) {
                var output = exchange.getOutputStream();
                byte[] body = switch (reply) {
                    case MALFORMED_JSON -> "{]".getBytes(StandardCharsets.US_ASCII);
                    default -> status == 200 || redirect != null ? json.writeValueAsBytes(record)
                            : "not a JSON record".getBytes(StandardCharsets.US_ASCII);
                };
                String coding = "";
                if (reply == Reply.GZIP_OK || reply == Reply.DEFLATE_OK) {
                    var compressed = new ByteArrayOutputStream();
                    try (var encoder = reply == Reply.GZIP_OK ? new GZIPOutputStream(compressed) : new DeflaterOutputStream(compressed)) {
                        encoder.write(body);
                    }
                    body = compressed.toByteArray();
                    coding = "Content-Encoding: " + (reply == Reply.GZIP_OK ? "gzip" : "deflate") + "\r\n";
                }
                int extra = switch (reply) {
                    case TRUNCATED_OK, TRUNCATED_404, STALLED_OK, STALLED_404 -> 1;
                    default -> 0;
                };
                String location = redirect == null ? "" : "Location: http://127.0.0.1:" + redirect.getLocalPort() + "/other\r\n";
                output.write(("HTTP/1.1 " + status + " Test\r\nContent-Type: application/json\r\nConnection: close\r\n"
                        + location + coding + "Content-Length: "
                        + (body.length + extra) + "\r\n\r\n").getBytes(StandardCharsets.US_ASCII));
                output.write(body, 0, body.length - 1);
                output.flush();
                if (extra == 0) {
                    // No fixture EOF: the last byte, not the header or connection close, completes the message.
                    assertThrows(TimeoutException.class, () -> response.get(250, TimeUnit.MILLISECONDS));
                    output.write(body[body.length - 1]);
                    output.flush();
                } else {
                    output.write(body[body.length - 1]);
                    output.flush();
                    if (!stalled) exchange.shutdownOutput();
                }
            }
            if (close != null) {
                assertTrue(close.entered.await(14, TimeUnit.SECONDS), "client reached the socket close fence");
                if (stalled) {
                    long elapsedMs = TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - start);
                    assertTrue(elapsedMs >= 9000 && elapsedMs < 15000, "native ten-second budget: " + elapsedMs + " ms");
                }
                assertFalse(started.await(1, TimeUnit.SECONDS),
                        "MVC must not answer while the client is still closing the upstream socket");
                close.resume.countDown();
            }
            var result = response.get(16, TimeUnit.SECONDS);
            if (close != null) {
                exchange.setSoTimeout(1000);
                assertPeerClosed(request);
            }
            assertEquals(expected, result.statusCode(), reply.toString());
            if (expected == 200) {
                assertEquals(json.readTree(json.writeValueAsBytes(record)), json.readTree(result.body()));
            } else {
                assertEquals("application/problem+json", result.headers().firstValue("Content-Type").orElse(""));
                assertEquals(expected, json.readTree(result.body()).get("status").intValue());
            }
            if (redirect != null) assertNoConnection(redirect, "no request to the redirect target");
            if (close == null) assertPeerClosed(request);
        }
        assertNoConnection(upstream, "no second connection to the upstream");
    }

    private static void assertPeerClosed(BufferedReader request) throws Exception {
        try {
            assertEquals(-1, request.read(), "owned peer observes close without releasing the stall");
        } catch (SocketException closed) {
            assertEquals("Connection reset", closed.getMessage());
        }
    }

    private static BufferedReader readRequest(Socket peer, String path) throws Exception {
        var request = new BufferedReader(new InputStreamReader(peer.getInputStream(), StandardCharsets.US_ASCII));
        assertEquals("GET " + path + " HTTP/1.1", request.readLine());
        var offers = new java.util.ArrayList<String>();
        while (true) {
            String line = request.readLine();
            assertNotNull(line, "complete upstream request headers");
            if (line.isEmpty()) break;
            if (line.regionMatches(true, 0, "Accept-Encoding:", 0, 16)) offers.add(line.substring(16).trim());
        }
        assertEquals(List.of("gzip", "deflate"), offers);
        return request;
    }

    private static void assertNoSecondRequest(Socket peer, BufferedReader request) throws Exception {
        peer.setSoTimeout(250);
        try {
            assertEquals(-1, request.read(), "no second GET on the same connection");
        } catch (SocketTimeoutException pending) {
            // A reusable connection may remain idle after a completed response.
        }
    }

    private static void assertNoConnection(ServerSocket listener, String description) throws Exception {
        int timeout = listener.getSoTimeout();
        listener.setSoTimeout(250);
        try {
            assertThrows(SocketTimeoutException.class, () -> {
                try (var extra = listener.accept()) {
                    fail(description);
                }
            });
        } finally {
            listener.setSoTimeout(timeout);
        }
    }

    @ParameterizedTest
    @ValueSource(ints = {200, 404})
    void lateFrameCannotWinWhileAbortIsQueued(int status) throws Exception {
        var abort = new CompletableFuture<Runnable>();
        var uri = URI.create(sourceBase + "/catalog/records/record_1");
        try (var tasks = Executors.newVirtualThreadPerTaskExecutor(); var client = new JsonRecordRead()) {
            long start = System.nanoTime();
            var result = tasks.submit(() -> client.get(uri, null, json, CatalogRecord.class, "catalog", abort::complete));
            try (var peer = upstream.accept()) {
                peer.setSoTimeout(5000);
                var request = readRequest(peer, "/catalog/records/record_1");
                var record = new CatalogRecord("record_1", "Title", "Subtitle", "Description", List.of(), List.of(), List.of());
                byte[] body = status == 200 ? json.writeValueAsBytes(record) : new byte[] {'n', 'o'};
                var output = peer.getOutputStream();
                output.write(("HTTP/1.1 " + status + " Test\r\nContent-Length: " + body.length + "\r\n\r\n")
                        .getBytes(StandardCharsets.US_ASCII));
                output.write(body, 0, body.length - 1);
                output.flush();
                var queued = abort.get(14, TimeUnit.SECONDS);
                try {
                    assertTrue(System.nanoTime() - start >= TimeUnit.SECONDS.toNanos(10), "abort queued at or after the ten-second budget");
                    assertFalse(result.isDone(), "the read still needs its last framed byte");
                    output.write(body[body.length - 1]);
                    output.flush();
                    var failure = assertThrows(ExecutionException.class, () -> result.get(3, TimeUnit.SECONDS));
                    var io = assertInstanceOf(ResourceAccessException.class, failure.getCause());
                    assertInstanceOf(HttpTimeoutException.class, io.getCause());
                } finally {
                    queued.run();
                }
                assertNoSecondRequest(peer, request);
            }
        }
        assertNoConnection(upstream, "no retry after a late response");
    }

    // Test-only wrapper around the real pooled connection; keep the underlying socket and close intact.
    private static final class CloseGate implements AutoCloseable {
        private static final ConcurrentHashMap<SocketAddress, CloseGate> GATES = new ConcurrentHashMap<>();
        private final SocketAddress local;
        private final SocketAddress remote;
        final CountDownLatch entered = new CountDownLatch(1);
        final CountDownLatch resume = new CountDownLatch(1);

        CloseGate(Socket exchange) {
            local = exchange.getRemoteSocketAddress();
            remote = exchange.getLocalSocketAddress();
            assertNull(GATES.putIfAbsent(local, this));
        }

        static ManagedHttpClientConnection connection(Socket socket) throws java.io.IOException {
            var delegate = ManagedHttpClientConnectionFactory.INSTANCE.createConnection(socket);
            return (ManagedHttpClientConnection) Proxy.newProxyInstance(
                    ManagedHttpClientConnection.class.getClassLoader(), new Class<?>[] {ManagedHttpClientConnection.class},
                    (proxy, method, args) -> {
                        if (method.getName().equals("close")) {
                            var local = delegate.getLocalAddress();
                            var gate = local == null ? null : GATES.get(local);
                            if (gate != null && gate.remote.equals(delegate.getRemoteAddress())) gate.pause();
                        }
                        try {
                            return method.invoke(delegate, args);
                        } catch (InvocationTargetException failure) {
                            throw failure.getCause();
                        }
                    });
        }

        private void pause() {
            entered.countDown();
            try {
                resume.await();
            } catch (InterruptedException interrupted) {
                Thread.currentThread().interrupt();
            }
        }

        @Override public void close() {
            resume.countDown();
            GATES.remove(local, this);
        }
    }
}
