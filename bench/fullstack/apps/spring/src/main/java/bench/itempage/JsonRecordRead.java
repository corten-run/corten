package bench.itempage;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.PushbackInputStream;
import java.net.URI;
import java.net.http.HttpTimeoutException;
import java.util.Locale;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import java.util.concurrent.TimeUnit;
import java.util.zip.GZIPInputStream;
import java.util.zip.InflaterInputStream;
import org.apache.hc.client5.http.classic.methods.HttpGet;
import org.apache.hc.client5.http.config.RequestConfig;
import org.apache.hc.client5.http.impl.classic.CloseableHttpClient;
import org.apache.hc.client5.http.impl.classic.HttpClients;
import org.apache.hc.client5.http.impl.io.PoolingHttpClientConnectionManagerBuilder;
import org.apache.hc.client5.http.io.ManagedHttpClientConnection;
import org.apache.hc.core5.http.ClassicHttpResponse;
import org.apache.hc.core5.http.io.HttpConnectionFactory;
import org.apache.hc.core5.io.CloseMode;
import org.apache.hc.core5.util.TimeValue;
import org.springframework.util.StreamUtils;
import org.springframework.web.client.ResourceAccessException;
import tools.jackson.databind.ObjectMapper;

final class JsonRecordRead implements AutoCloseable {
    private static final TimeValue REUSE_IDLE = TimeValue.ofSeconds(1);
    private final CloseableHttpClient client;

    JsonRecordRead() {
        this(null);
    }

    JsonRecordRead(HttpConnectionFactory<ManagedHttpClientConnection> connectionFactory) {
        var connections = PoolingHttpClientConnectionManagerBuilder.create()
                .setMaxConnTotal(Integer.MAX_VALUE).setMaxConnPerRoute(Integer.MAX_VALUE);
        if (connectionFactory != null) connections.setConnectionFactory(connectionFactory);
        client = HttpClients.custom().setConnectionManager(connections.build())
                .setKeepAliveStrategy((response, context) -> REUSE_IDLE)
                .evictExpiredConnections().evictIdleConnections(REUSE_IDLE)
                .setDefaultRequestConfig(RequestConfig.custom().setAuthenticationEnabled(false).build())
                .disableAutomaticRetries().disableRedirectHandling().disableCookieManagement()
                .disableContentCompression().disableDefaultUserAgent().build();
    }

    @Override public void close() {
        client.close(CloseMode.IMMEDIATE);
    }

    <T> T get(URI uri, String traceparent, ObjectMapper json, Class<T> type, String source) {
        return get(uri, traceparent, json, type, source, null);
    }

    <T> T get(URI uri, String traceparent, ObjectMapper json, Class<T> type, String source, Executor abortExecutor) {
        var request = new HttpGet(uri);
        request.addHeader("Accept-Encoding", "gzip");
        request.addHeader("Accept-Encoding", "deflate");
        if (traceparent != null) request.addHeader("traceparent", traceparent);
        try (var deadline = new Deadline(request, abortExecutor)) {
            boolean headers = false;
            try (var response = client.executeOpen(null, request, null)) {
                headers = true;
                T record;
                try {
                    record = read(response, json, type, source);
                } catch (IOException | RuntimeException failure) {
                    // Do not let response.close drain an unfinished entity after a read/parse failure.
                    deadline.abort(false);
                    throw failure;
                }
                deadline.complete();
                return record;
            } catch (IOException failure) {
                if (!headers && deadline.expired()) throw new HttpTimeoutException("request timed out before headers");
                throw failure;
            }
        } catch (IOException failure) {
            throw new ResourceAccessException(source + " upstream I/O failure", failure);
        }
    }

    private static <T> T read(ClassicHttpResponse response, ObjectMapper json, Class<T> type, String source)
            throws IOException {
        var entity = response.getEntity();
        var body = entity == null ? InputStream.nullInputStream() : entity.getContent();
        int status = response.getCode();
        if (status != 200) {
            body.transferTo(OutputStream.nullOutputStream());
            if (status == 404) return null;
            throw new IllegalStateException(source + " API returned " + status);
        }

        try (var decoded = decodedBody(body, entity == null ? null : entity.getContentEncoding())) {
            T record = json.readValue(decoded, type);
            body.transferTo(OutputStream.nullOutputStream());
            if (record == null) throw new IllegalStateException("Missing " + source + " record");
            return record;
        }
    }

    private static InputStream decodedBody(InputStream body, String contentEncoding) throws IOException {
        var input = StreamUtils.nonClosing(body);
        var encoding = contentEncoding == null ? "" : contentEncoding.toLowerCase(Locale.ROOT);
        if (!encoding.equals("gzip") && !encoding.equals("deflate")) return input;
        var encoded = new PushbackInputStream(input);
        int first = encoded.read();
        if (first < 0) return encoded;
        encoded.unread(first);
        return encoding.equals("gzip") ? new GZIPInputStream(encoded) : new InflaterInputStream(encoded);
    }

    // Classic execution discards its leased connection before propagating a transport failure.
    // For an asynchronous deadline abort, also wait for this request's cancel call to finish.
    private static final class Deadline implements AutoCloseable {
        private static final long BUDGET_NANOS = TimeUnit.SECONDS.toNanos(10);
        private final HttpGet request;
        private final long start = System.nanoTime();
        private final CompletableFuture<Void> timer = new CompletableFuture<>();
        private boolean finished;
        private boolean expired;

        Deadline(HttpGet request, Executor abortExecutor) {
            this.request = request;
            timer.completeOnTimeout(null, BUDGET_NANOS - (System.nanoTime() - start), TimeUnit.NANOSECONDS)
                    .thenRunAsync(() -> abort(true), abortExecutor == null ? timer.defaultExecutor() : abortExecutor);
        }

        synchronized void complete() throws HttpTimeoutException {
            if (expired || System.nanoTime() - start >= BUDGET_NANOS)
                throw new HttpTimeoutException("upstream response completed after deadline");
            finished = true;
        }

        synchronized void abort(boolean timedOut) {
            if (finished) return;
            finished = true;
            expired = timedOut;
            request.cancel();
        }

        synchronized boolean expired() {
            return expired;
        }

        @Override public synchronized void close() {
            finished = true;
            timer.cancel(false);
        }
    }
}
