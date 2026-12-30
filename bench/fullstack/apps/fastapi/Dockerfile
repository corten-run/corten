FROM python:3.15.3-slim@sha256:0f67aa500f18586fe4e9bb124c4431661e28e5254fddab76027fc8b8fc751b8a
WORKDIR /app
ENV PYTHONDONTWRITEBYTECODE=1 PYTHONUNBUFFERED=1
COPY requirements.txt ./
RUN pip install --no-cache-dir -r requirements.txt
COPY . .
ADD --checksum=sha256:fd25ba3fe5e44768756f23862a6daa4f928192199a121e825e882e719bc8aabd https://unpkg.com/htmx.org@4.0.2/dist/htmx.min.js static/htmx.min.js
EXPOSE 8080
# FastAPI's documented production command (fastapi run: uvicorn, no reload). One process, as its
# container guide recommends where the container is given its CPUs (one here), and as the live
# benchmark needs: every stream and the publisher in one process.
# The matched tier's profile (PROFILE=matched) runs the same uvicorn as FastAPI's "Run a Server
# Manually" starts it, since `fastapi run` has no setting for uvicorn's connection cap
# (--limit-concurrency, MAX_CONNECTIONS; past it uvicorn answers 503).
# Catalog's lean profile disables only access logs, retaining uvicorn's error logs and defaults.
CMD ["sh", "-c", "if [ \"$PROFILE\" = matched ]; then exec uvicorn app.main:app --host 0.0.0.0 --port 8080 ${MAX_CONNECTIONS:+--limit-concurrency \"$MAX_CONNECTIONS\"}; elif [ \"$PROFILE\" = catalog-lean ]; then exec uvicorn app.main:app --host 0.0.0.0 --port 8080 --no-access-log; else exec fastapi run app/main.py --host 0.0.0.0 --port 8080; fi"]
