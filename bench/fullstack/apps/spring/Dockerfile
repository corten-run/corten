FROM maven:3.10-eclipse-temurin-27@sha256:d83a21e811015316979636601b39ad091a98b3dd544268e4ebb3521401daa6b4 AS build
WORKDIR /src
COPY pom.xml ./
# .mvn/maven.config retries each 429 or 503 a bounded number of times, and reaches Maven Central
# through Google's mirror of it with strict checksums (.mvn/settings.xml), after hosted runners were
# rate limited by Central past every retry (#1763): a host change, not a dependency change.
# Each Maven run below also has a total bound, inside the image build's hour, and logs each
# transfer so a stopped build names the one in flight. It changes how dependencies are fetched,
# never which. package stays online: two cold local builds saw it fetch nothing after go-offline,
# in 41 and 59 s, so its 3-minute bound is provisional; its margin on a hosted runner is unmeasured.
COPY .mvn ./.mvn
RUN timeout --verbose --kill-after=10s 15m mvn -B dependency:go-offline
COPY src ./src
ADD --checksum=sha256:fd25ba3fe5e44768756f23862a6daa4f928192199a121e825e882e719bc8aabd https://unpkg.com/htmx.org@4.0.2/dist/htmx.min.js src/main/resources/static/htmx.min.js
RUN timeout --verbose --kill-after=10s 3m mvn -B package -DskipTests

FROM eclipse-temurin:27-jre@sha256:e75a6c838b4ae25e225bd1c3d9cec1e705a2f451ab766b14315b93882623267d
WORKDIR /app
COPY --from=build /src/target/app.jar ./
EXPOSE 8080
ENTRYPOINT ["java", "-jar", "app.jar"]
