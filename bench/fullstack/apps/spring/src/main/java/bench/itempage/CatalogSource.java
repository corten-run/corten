package bench.itempage;

import java.io.File;
import java.net.http.HttpClient;
import java.time.Duration;
import java.util.Map;
import org.springframework.http.client.JdkClientHttpRequestFactory;
import org.springframework.stereotype.Component;
import org.springframework.web.client.RestClient;
import tools.jackson.core.type.TypeReference;
import tools.jackson.databind.ObjectMapper;

@Component
public class CatalogSource {
    private final ObjectMapper json;
    private final RestClient api;
    private final RestClient jsonApi;
    private final Map<String, CatalogRecord> fixture;

    @org.springframework.beans.factory.annotation.Autowired
    public CatalogSource(ObjectMapper json) {
        this(json, System.getenv().getOrDefault("API_BASE", "http://localhost:8080"),
                "fixture".equals(System.getenv("CATALOG_SOURCE"))
                        ? System.getenv().getOrDefault("CATALOG_FIXTURE_PATH", "/fixtures/catalog.json") : null);
    }

    CatalogSource(ObjectMapper json, String base, String fixturePath) {
        this.json = json;
        var client = HttpClient.newHttpClient();
        api = RestClient.builder().baseUrl(base).requestFactory(new JdkClientHttpRequestFactory(client)).build();
        var bounded = new JdkClientHttpRequestFactory(client);
        bounded.setReadTimeout(Duration.ofSeconds(10));
        jsonApi = api.mutate().requestFactory(bounded).build();
        fixture = fixturePath != null
                ? json.readValue(new File(fixturePath),
                        new TypeReference<Map<String, CatalogRecord>>() {})
                : null;
    }

    public CatalogRecord get(String id) {
        return get(api, id);
    }

    public CatalogRecord getJson(String id) {
        return get(jsonApi, id);
    }

    private CatalogRecord get(RestClient upstream, String id) {
        if (fixture != null) return fixture.get(id);
        return upstream.get().uri("/catalog/records/{id}", id).exchange((req, res) -> {
            if (res.getStatusCode().value() == 404) return null;
            if (res.getStatusCode().value() != 200) throw new IllegalStateException("catalog API returned " + res.getStatusCode());
            var record = json.readValue(res.getBody(), CatalogRecord.class);
            if (record == null) throw new IllegalStateException("Missing catalog record");
            return record;
        });
    }
}
