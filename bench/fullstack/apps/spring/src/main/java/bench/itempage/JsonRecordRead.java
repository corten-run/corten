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
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.concurrent.CancellationException;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Executor;
import java.util.concurrent.Executors;
import java.util.concurrent.Flow;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.zip.GZIPInputStream;
import java.util.zip.InflaterInputStream;
import org.springframework.util.StreamUtils;
import org.springframework.web.client.ResourceAccessException;
import tools.jackson.databind.ObjectMapper;

final class JsonRecordRead {
    // One record client per application client, created once; lookups take no lock.
    private static final ConcurrentHashMap<HttpClient, RecordClient> CLIENTS = new ConcurrentHashMap<>();

    private JsonRecordRead() {}

    static <T> T get(HttpClient client, URI uri, String traceparent, ObjectMapper json, Class<T> type, String source) {
        return get(client, uri, traceparent, json, type, source, null);
    }

    static <T> T get(HttpClient client, URI uri, String traceparent, ObjectMapper json, Class<T> type, String source,
                     Executor abortExecutor) {
        // Match the Spring JDK factory's encoding offer on a pooled client.
        var request = HttpRequest.newBuilder(uri).headers("Accept-Encoding", "gzip", "Accept-Encoding", "deflate");
        if (traceparent != null) request.header("traceparent", traceparent);
        var transport = recordClient(client);
        long start = System.nanoTime();
        var exchange = transport.client.sendAsync(request.GET().build(), info -> ownedBody());
        try (var deadline = new Deadline(exchange, start, abortExecutor)) {
            HttpResponse<InputStream> response;
            try {
                response = exchange.get();
            } catch (CancellationException | ExecutionException failure) {
                transport.executor.awaitActiveTasks();
                if (deadline.expired()) throw new HttpTimeoutException("request timed out before headers");
                if (failure.getCause() instanceof IOException io) throw io;
                throw new IOException("upstream request failed", failure);
            } catch (InterruptedException interrupted) {
                deadline.abort(false);
                transport.executor.awaitActiveTasks();
                Thread.currentThread().interrupt();
                throw new IOException("upstream request interrupted", interrupted);
            }
            T record = null;
            try (var body = response.body()) {
                int status = response.statusCode();
                if (status != 200) {
                    body.transferTo(OutputStream.nullOutputStream());
                    if (status != 404) throw new IllegalStateException(source + " API returned " + status);
                } else {
                    try (var decoded = decodedBody(body, response)) {
                        record = json.readValue(decoded, type);
                        body.transferTo(OutputStream.nullOutputStream());
                        if (record == null) throw new IllegalStateException("Missing " + source + " record");
                    }
                }
            }
            deadline.complete();
            return record;
        } catch (IOException failure) {
            throw new ResourceAccessException(source + " upstream I/O failure", failure);
        }
    }

    private static RecordClient recordClient(HttpClient source) {
        return CLIENTS.computeIfAbsent(source, RecordClient::new);
    }

    private static final class RecordClient {
        final ReadExecutor executor = new ReadExecutor();
        final HttpClient client;

        RecordClient(HttpClient source) {
            var builder = HttpClient.newBuilder().executor(executor).version(source.version())
                    .followRedirects(source.followRedirects()).sslContext(source.sslContext())
                    .sslParameters(source.sslParameters());
            source.proxy().ifPresent(builder::proxy);
            source.connectTimeout().ifPresent(builder::connectTimeout);
            client = builder.build();
        }
    }

    // On the pinned JDK, the HTTP/1.1 receive task can fail the header future before closing its
    // channel. Wait for tasks already executing on this client, not for future work or for a timer.
    private static final class ReadExecutor implements Executor {
        private static final Executor WORKERS = Executors.newCachedThreadPool(
                Thread.ofPlatform().daemon().name("record-http-", 0).factory());
        private final Set<CompletableFuture<Void>> active = new HashSet<>();

        @Override public void execute(Runnable task) {
            WORKERS.execute(() -> {
                var done = new CompletableFuture<Void>();
                synchronized (active) { active.add(done); }
                try {
                    task.run();
                } finally {
                    synchronized (active) { active.remove(done); }
                    done.complete(null);
                }
            });
        }

        void awaitActiveTasks() {
            List<CompletableFuture<Void>> running;
            synchronized (active) { running = List.copyOf(active); }
            for (var done : running) done.join();
        }
    }

    private static HttpResponse.BodySubscriber<InputStream> ownedBody() {
        var stream = HttpResponse.BodySubscribers.ofInputStream();
        // Until onSubscribe returns, closing the stock stream can only mark it closed, not cancel the transport.
        var subscribed = new CompletableFuture<InputStream>();
        return new HttpResponse.BodySubscriber<>() {
            private Flow.Subscription subscription;

            @Override public CompletionStage<InputStream> getBody() { return subscribed; }
            @Override public void onSubscribe(Flow.Subscription subscription) {
                this.subscription = subscription;
                stream.onSubscribe(subscription);
                subscribed.complete(stream.getBody().toCompletableFuture().join());
            }
            @Override public void onNext(List<ByteBuffer> bytes) { stream.onNext(bytes); }
            @Override public void onError(Throwable failure) {
                // The stock subscriber clears its subscription and wakes its reader in onError.
                // Cancel our subscription first; the pinned HTTP/1.1 short-body path closes here.
                var upstream = subscription;
                subscription = null;
                try {
                    if (upstream != null) upstream.cancel();
                } finally {
                    stream.onError(failure);
                    subscribed.completeExceptionally(failure);
                }
            }
            @Override public void onComplete() {
                subscription = null;
                stream.onComplete();
            }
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
        private static final long BUDGET_NANOS = TimeUnit.SECONDS.toNanos(10);
        private final CompletableFuture<HttpResponse<InputStream>> exchange;
        private final long start;
        private final CompletableFuture<Void> timer = new CompletableFuture<>();
        private boolean finished;
        private boolean expired;
        private IOException closeFailure;

        Deadline(CompletableFuture<HttpResponse<InputStream>> exchange, long start, Executor abortExecutor) {
            this.exchange = exchange;
            this.start = start;
            timer.completeOnTimeout(null, BUDGET_NANOS - (System.nanoTime() - start), TimeUnit.NANOSECONDS)
                    .thenRunAsync(() -> abort(true), abortExecutor == null ? timer.defaultExecutor() : abortExecutor);
        }

        synchronized void complete() throws HttpTimeoutException {
            // The timer can be due while its abort is still queued.
            if (expired || System.nanoTime() - start >= BUDGET_NANOS)
                throw new HttpTimeoutException("upstream response completed after deadline");
            finished = true;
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
