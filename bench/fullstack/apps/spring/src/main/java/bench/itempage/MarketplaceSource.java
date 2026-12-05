package bench.itempage;

import java.io.File;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpTimeoutException;
import java.time.Duration;
import java.util.Map;
import jakarta.annotation.PreDestroy;
import org.springframework.http.HttpStatus;
import org.springframework.http.client.JdkClientHttpRequestFactory;
import org.springframework.stereotype.Component;
import org.springframework.web.client.ResourceAccessException;
import org.springframework.web.client.RestClient;
import org.springframework.web.server.ResponseStatusException;
import org.springframework.web.util.UriComponentsBuilder;
import tools.jackson.core.type.TypeReference;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.ObjectReader;
import tools.jackson.databind.DeserializationFeature;
import tools.jackson.databind.MapperFeature;
import tools.jackson.databind.cfg.CoercionAction;
import tools.jackson.databind.cfg.CoercionInputShape;
import tools.jackson.databind.type.LogicalType;

@Component
public class MarketplaceSource implements AutoCloseable {
    private static final Duration UPSTREAM_DEADLINE = Duration.ofSeconds(10);

    private final ObjectMapper json;
    private final RestClient api;
    private final RestClient boundedApi;
    private final JsonRecordRead records;
    private final String base;
    private final Map<String, MarketplaceRecord> fixture;
    private final ObjectMapper writeJson;
    private final ObjectReader writeRecord;

    @org.springframework.beans.factory.annotation.Autowired
    public MarketplaceSource(ObjectMapper json) {
        this(json, System.getenv().getOrDefault("API_BASE", "http://localhost:8080"),
                "fixture".equals(System.getenv("MARKETPLACE_SOURCE"))
                        ? System.getenv().getOrDefault("MARKETPLACE_FIXTURE_PATH", "/fixtures/marketplace.json") : null,
                System.getenv("PROFILE"));
    }

    MarketplaceSource(ObjectMapper json, String base, String fixturePath) {
        this(json, base, fixturePath, null);
    }

    MarketplaceSource(ObjectMapper json, String base, String fixturePath, String profile) {
        this(json, base, fixturePath, profile, null);
    }

    MarketplaceSource(ObjectMapper json, String base, String fixturePath, String profile, JsonRecordRead records) {
        this.json = json;
        writeJson = json.rebuild()
                .enable(DeserializationFeature.FAIL_ON_MISSING_CREATOR_PROPERTIES,
                        DeserializationFeature.FAIL_ON_NULL_FOR_PRIMITIVES,
                        DeserializationFeature.FAIL_ON_UNKNOWN_PROPERTIES)
                .disable(DeserializationFeature.ACCEPT_FLOAT_AS_INT)
                .disable(MapperFeature.ALLOW_COERCION_OF_SCALARS)
                .withCoercionConfig(LogicalType.Textual, config -> config
                        .setCoercion(CoercionInputShape.Integer, CoercionAction.Fail)
                        .setCoercion(CoercionInputShape.Float, CoercionAction.Fail)
                        .setCoercion(CoercionInputShape.Boolean, CoercionAction.Fail))
                .build();
        writeRecord = writeJson.readerFor(MarketplaceRecord.class);
        this.base = base;
        if (fixturePath == null) UriComponentsBuilder.fromUriString(base);
        var client = HttpClient.newBuilder().followRedirects(HttpClient.Redirect.NEVER).build();
        boundedApi = restClient(client, UPSTREAM_DEADLINE);
        api = "matched".equals(profile) ? boundedApi : restClient(client, null);
        fixture = fixturePath != null
                ? writeJson.readValue(new File(fixturePath),
                        new TypeReference<Map<String, MarketplaceRecord>>() {}) : null;
        this.records = records == null && fixturePath == null ? new JsonRecordRead() : records;
    }

    private static RestClient restClient(HttpClient client, Duration deadline) {
        var factory = new JdkClientHttpRequestFactory(client);
        if (deadline != null) factory.setReadTimeout(deadline);
        return RestClient.builder().requestFactory(factory).build();
    }

    @PreDestroy
    @Override public void close() {
        if (records != null) records.close();
    }

    public MarketplaceRecord get(String id) {
        return get(id, null);
    }

    public MarketplaceRecord get(String id, String traceparent) {
        return get(id, false, traceparent);
    }

    public MarketplaceRecord getJson(String id, String traceparent) {
        if (fixture != null) return fixture.get(id);
        try {
            return records.get(recordUri(id), traceparent, json, MarketplaceRecord.class, "marketplace");
        } catch (ResourceAccessException failure) {
            if (failure.getCause() instanceof HttpTimeoutException)
                throw new ResponseStatusException(HttpStatus.GATEWAY_TIMEOUT, null, failure);
            throw failure;
        }
    }

    public MarketplaceRecord getForWrite(String id) {
        return getForWrite(id, null);
    }

    public MarketplaceRecord getForWrite(String id, String traceparent) {
        return get(id, true, traceparent);
    }

    private URI recordUri(String id) {
        return UriComponentsBuilder.fromUriString(base).path("/marketplace/records/{id}").encode().buildAndExpand(id).toUri();
    }

    private MarketplaceRecord get(String id, boolean write, String traceparent) {
        if (fixture != null) return fixture.get(id);
        var read = api.get().uri(recordUri(id));
        if (traceparent != null) read.header("traceparent", traceparent);
        try {
            return read.exchange((req, res) -> {
                if (res.getStatusCode().value() == 404) return null;
                if (res.getStatusCode().value() != 200) throw new IllegalStateException("marketplace API returned " + res.getStatusCode());
                MarketplaceRecord record = write ? writeRecord.readValue(res.getBody())
                        : json.readValue(res.getBody(), MarketplaceRecord.class);
                if (record == null) throw new IllegalStateException("Missing marketplace record");
                return record;
            });
        } catch (ResourceAccessException failure) {
            if (api == boundedApi && failure.getCause() instanceof HttpTimeoutException)
                throw new ResponseStatusException(HttpStatus.GATEWAY_TIMEOUT, null, failure);
            throw failure;
        }
    }
}
