package bench.itempage;

import java.io.File;
import java.net.http.HttpClient;
import java.util.Map;
import jakarta.annotation.PreDestroy;
import org.springframework.http.client.JdkClientHttpRequestFactory;
import org.springframework.stereotype.Component;
import org.springframework.web.client.RestClient;
import org.springframework.web.util.DefaultUriBuilderFactory;
import tools.jackson.core.type.TypeReference;
import tools.jackson.databind.ObjectMapper;

@Component
public class CatalogSource implements AutoCloseable {
    private final ObjectMapper json;
    private final RestClient api;
    private final JsonRecordRead records;
    private final DefaultUriBuilderFactory uris;
    private final Map<String, CatalogRecord> fixture;

    @org.springframework.beans.factory.annotation.Autowired
    public CatalogSource(ObjectMapper json) {
        this(json, System.getenv().getOrDefault("API_BASE", "http://localhost:8080"),
                "fixture".equals(System.getenv("CATALOG_SOURCE"))
                        ? System.getenv().getOrDefault("CATALOG_FIXTURE_PATH", "/fixtures/catalog.json") : null);
    }

    CatalogSource(ObjectMapper json, String base, String fixturePath) {
        this(json, base, fixturePath, null);
    }

    CatalogSource(ObjectMapper json, String base, String fixturePath, JsonRecordRead records) {
        this.json = json;
        var client = HttpClient.newHttpClient();
        uris = new DefaultUriBuilderFactory(base);
        api = RestClient.builder().baseUrl(base).requestFactory(new JdkClientHttpRequestFactory(client)).build();
        fixture = fixturePath != null
                ? json.readValue(new File(fixturePath),
                        new TypeReference<Map<String, CatalogRecord>>() {})
                : null;
        this.records = records == null && fixturePath == null ? new JsonRecordRead() : records;
    }

    public CatalogRecord get(String id) {
        if (fixture != null) return fixture.get(id);
        return api.get().uri("/catalog/records/{id}", id).exchange((req, res) -> {
            if (res.getStatusCode().value() == 404) return null;
            if (res.getStatusCode().value() != 200) throw new IllegalStateException("catalog API returned " + res.getStatusCode());
            var record = json.readValue(res.getBody(), CatalogRecord.class);
            if (record == null) throw new IllegalStateException("Missing catalog record");
            return record;
        });
    }

    public CatalogRecord getJson(String id) {
        if (fixture != null) return fixture.get(id);
        return records.get(uris.expand("/catalog/records/{id}", id), null, json, CatalogRecord.class, "catalog");
    }

    @PreDestroy
    @Override public void close() {
        if (records != null) records.close();
    }
}
