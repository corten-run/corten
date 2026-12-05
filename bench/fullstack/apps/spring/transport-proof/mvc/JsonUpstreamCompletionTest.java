package bench.itempage;

import static org.junit.jupiter.api.Assertions.*;

import java.io.BufferedReader;
import java.io.ByteArrayOutputStream;
import java.io.InputStreamReader;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.SocketTimeoutException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.logging.Handler;
import java.util.logging.LogRecord;
import java.util.logging.Logger;
import java.util.zip.DeflaterOutputStream;
import java.util.zip.GZIPOutputStream;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Timeout;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.EnumSource;
import org.springframework.boot.autoconfigure.EnableAutoConfiguration;
import org.springframework.boot.builder.SpringApplicationBuilder;
import org.springframework.boot.web.server.context.WebServerApplicationContext;
import org.springframework.context.ConfigurableApplicationContext;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.context.annotation.Import;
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
        @Bean CatalogSource catalogSource(ObjectMapper mapper) { return new CatalogSource(mapper, sourceBase, null); }
        @Bean MarketplaceSource marketplaceSource(ObjectMapper mapper) {
            return new MarketplaceSource(mapper, sourceBase, null);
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
        STALLED_OK, STALLED_404, HELD_HEADERS, NO_HEADERS
    }

    @ParameterizedTest
    @EnumSource(Reply.class)
    void catalog(Reply reply) throws Exception {
        var record = new CatalogRecord("record_1", "Title", "Subtitle", "Description", List.of(), List.of(), List.of());
        observe(reply, "catalog", "record_1", record);
    }

    @ParameterizedTest
    @EnumSource(Reply.class)
    void marketplace(Reply reply) throws Exception {
        observe(reply, "marketplace", "item_1", MarketplaceTest.sample());
    }

    private void observe(Reply reply, String route, String id, Object record) throws Exception {
        int status = switch (reply) {
            case OK, GZIP_OK, DEFLATE_OK, TRUNCATED_OK, STALLED_OK -> 200;
            case MISSING, CHUNKED_404, TRUNCATED_404, TRUNCATED_CHUNKED_404, STALLED_404 -> 404;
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
        long start = System.nanoTime();
        var started = new CountDownLatch(1);
        var response = caller.sendAsync(HttpRequest.newBuilder(URI.create(appBase + "/api/" + route + "/" + id))
                .timeout(Duration.ofSeconds(18)).build(), info -> {
                    started.countDown();
                    return HttpResponse.BodySubscribers.ofString(StandardCharsets.UTF_8);
                });
        try (var exchange = upstream.accept(); var close = stalled ? new CloseGate(exchange) : null) {
            exchange.setSoTimeout(5000);
            var request = new BufferedReader(new InputStreamReader(exchange.getInputStream(), StandardCharsets.US_ASCII));
            assertEquals("GET /" + route + "/records/" + id + " HTTP/1.1", request.readLine());
            var offers = new java.util.ArrayList<String>();
            String line;
            do {
                line = request.readLine();
                assertNotNull(line, "complete upstream request headers");
                if (line.regionMatches(true, 0, "Accept-Encoding:", 0, 16)) offers.add(line.substring(16).trim());
            } while (!line.isEmpty());
            assertEquals(List.of("gzip", "deflate"), offers);

            if (reply == Reply.NO_HEADERS) {
                exchange.shutdownOutput();
            } else if (reply == Reply.CHUNKED_404 || reply == Reply.TRUNCATED_CHUNKED_404) {
                var output = exchange.getOutputStream();
                output.write(("HTTP/1.1 404 Test\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked"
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
                byte[] body = status == 200 ? json.writeValueAsBytes(record) : "not a JSON record".getBytes(StandardCharsets.US_ASCII);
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
                output.write(("HTTP/1.1 " + status + " Test\r\nContent-Type: application/json\r\n" + coding + "Content-Length: "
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
            if (stalled) {
                assertTrue(close.entered.await(14, TimeUnit.SECONDS), "JDK reached the socket close fence");
                long elapsedMs = TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - start);
                assertTrue(elapsedMs >= 9000 && elapsedMs < 15000, "native ten-second budget: " + elapsedMs + " ms");
                assertFalse(started.await(1, TimeUnit.SECONDS),
                        "MVC must not answer while the pinned JDK is still closing the upstream socket");
                close.resume.countDown();
            }
            var result = response.get(16, TimeUnit.SECONDS);
            if (stalled) {
                exchange.setSoTimeout(1000);
                assertEquals(-1, request.read(), "owned peer observes close without releasing the stall");
            }
            assertEquals(expected, result.statusCode(), reply.toString());
            if (expected == 200) {
                assertEquals(json.readTree(json.writeValueAsBytes(record)), json.readTree(result.body()));
            } else {
                assertEquals("application/problem+json", result.headers().firstValue("Content-Type").orElse(""));
                assertEquals(expected, json.readTree(result.body()).get("status").intValue());
            }
            exchange.setSoTimeout(250);
            try {
                assertEquals(-1, request.read(), "no second GET on the same connection");
            } catch (SocketTimeoutException pending) {
                // A reusable connection may remain idle after a completed response.
            }
        }
        upstream.setSoTimeout(250);
        try {
            assertThrows(SocketTimeoutException.class, () -> {
                try (var extra = upstream.accept()) {
                    fail("a second connection reached the upstream");
                }
            });
        } finally {
            upstream.setSoTimeout(5000);
        }
    }

    // In Temurin 27.0.1.1+4, PlainHttpConnection.close logs this before signalClosed and chan.close.
    private static final class CloseGate extends Handler implements AutoCloseable {
        private final Logger logger = Logger.getLogger("jdk.httpclient.HttpClient");
        private final String endpoints;
        final CountDownLatch entered = new CountDownLatch(1);
        final CountDownLatch resume = new CountDownLatch(1);

        CloseGate(Socket exchange) {
            endpoints = "local=" + exchange.getRemoteSocketAddress() + " remote=" + exchange.getLocalSocketAddress() + "]";
            logger.addHandler(this);
        }

        @Override public void publish(LogRecord record) {
            var message = record.getMessage();
            if (!message.startsWith("CHANNEL: Closing channel: ") || !message.endsWith(endpoints)) return;
            entered.countDown();
            try {
                resume.await(6, TimeUnit.SECONDS);
            } catch (InterruptedException interrupted) {
                Thread.currentThread().interrupt();
            }
        }

        @Override public void flush() {}

        @Override public void close() {
            resume.countDown();
            logger.removeHandler(this);
        }
    }
}
