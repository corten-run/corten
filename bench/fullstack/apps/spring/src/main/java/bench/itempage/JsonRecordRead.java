package bench.itempage;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.PushbackInputStream;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.HttpTimeoutException;
import java.nio.ByteBuffer;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.CancellationException;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Flow;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.zip.GZIPInputStream;
import java.util.zip.InflaterInputStream;
import org.springframework.util.StreamUtils;
import org.springframework.web.client.ResourceAccessException;
import tools.jackson.databind.ObjectMapper;

final class JsonRecordRead {
    private JsonRecordRead() {}

    static <T> T get(HttpClient client, URI uri, String traceparent, ObjectMapper json, Class<T> type, String source) {
        // Match the Spring JDK factory's encoding offer on the same pooled client.
        var request = HttpRequest.newBuilder(uri).headers("Accept-Encoding", "gzip", "Accept-Encoding", "deflate");
        if (traceparent != null) request.header("traceparent", traceparent);
        long start = System.nanoTime();
        var exchange = client.sendAsync(request.GET().build(), info -> ownedBody());
        try (var deadline = new Deadline(exchange, start)) {
            HttpResponse<InputStream> response;
            try {
                response = exchange.get();
            } catch (CancellationException | ExecutionException failure) {
                if (deadline.expired()) throw new HttpTimeoutException("request timed out before headers");
                if (failure.getCause() instanceof IOException io) throw io;
                throw new IOException("upstream request failed", failure);
            } catch (InterruptedException interrupted) {
                deadline.abort(false);
                Thread.currentThread().interrupt();
                throw new IOException("upstream request interrupted", interrupted);
            }
            try (var body = response.body()) {
                int status = response.statusCode();
                if (status != 200) {
                    body.transferTo(OutputStream.nullOutputStream());
                    if (status == 404) return null;
                    throw new IllegalStateException(source + " API returned " + status);
                }
                try (var decoded = decodedBody(body, response)) {
                    var record = json.readValue(decoded, type);
                    body.transferTo(OutputStream.nullOutputStream());
                    if (record == null) throw new IllegalStateException("Missing " + source + " record");
                    return record;
                }
            }
        } catch (IOException failure) {
            throw new ResourceAccessException(source + " upstream I/O failure", failure);
        }
    }

    private static HttpResponse.BodySubscriber<InputStream> ownedBody() {
        var stream = HttpResponse.BodySubscribers.ofInputStream();
        // Until onSubscribe returns, closing the stock stream can only mark it closed, not cancel the transport.
        var subscribed = new CompletableFuture<InputStream>();
        return new HttpResponse.BodySubscriber<>() {
            @Override public CompletionStage<InputStream> getBody() { return subscribed; }
            @Override public void onSubscribe(Flow.Subscription subscription) {
                stream.onSubscribe(subscription);
                subscribed.complete(stream.getBody().toCompletableFuture().join());
            }
            @Override public void onNext(List<ByteBuffer> bytes) { stream.onNext(bytes); }
            @Override public void onError(Throwable failure) {
                stream.onError(failure);
                subscribed.completeExceptionally(failure);
            }
            @Override public void onComplete() { stream.onComplete(); }
        };
    }

    private static InputStream decodedBody(InputStream body, HttpResponse<?> response) throws IOException {
        var input = StreamUtils.nonClosing(body);
        var encoding = response.headers().firstValue("Content-Encoding").orElse("").toLowerCase(Locale.ROOT);
        if (!encoding.equals("gzip") && !encoding.equals("deflate")) return input;
        // An empty encoded response still has no JSON value, just as in the Spring factory.
        var encoded = new PushbackInputStream(input);
        int first = encoded.read();
        if (first < 0) return encoded;
        encoded.unread(first);
        return encoding.equals("gzip") ? new GZIPInputStream(encoded) : new InflaterInputStream(encoded);
    }

    // The pinned HTTP/1.1 client may notify the future or the stream before closing the channel.
    // Keep the caller in this exchange until the timeout's cancel/close call has returned.
    private static final class Deadline implements AutoCloseable {
        private final CompletableFuture<HttpResponse<InputStream>> exchange;
        private final CompletableFuture<Void> timer = new CompletableFuture<>();
        private boolean finished;
        private boolean expired;
        private IOException closeFailure;

        Deadline(CompletableFuture<HttpResponse<InputStream>> exchange, long start) {
            this.exchange = exchange;
            timer.completeOnTimeout(null, TimeUnit.SECONDS.toNanos(10) - (System.nanoTime() - start), TimeUnit.NANOSECONDS)
                    .thenRunAsync(() -> abort(true));
        }

        synchronized void abort(boolean timedOut) {
            if (finished) return;
            finished = true;
            expired = timedOut;
            exchange.cancel(true);
            // Headers may have won the race with cancellation, leaving a live response stream.
            if (exchange.state() == Future.State.SUCCESS) {
                try {
                    exchange.resultNow().body().close();
                } catch (IOException failure) {
                    closeFailure = failure;
                }
            }
        }

        synchronized boolean expired() {
            return expired;
        }

        @Override public synchronized void close() throws IOException {
            finished = true;
            timer.cancel(false);
            if (closeFailure != null) throw closeFailure;
        }
    }
}
