"""Launch the matched image using native Granian limits, not application caps."""
import os


def command(environ, *, asgi=False):
    # Granian 3 limits the requests queued for Python by this, not the open connections.
    queued = int(environ.get("MAX_CONNECTIONS", "1000"))
    if queued < 1:
        raise ValueError("MAX_CONNECTIONS must be positive")
    return [
        "granian", "--interface", "asgi" if asgi else "wsgi", "--workers", "1",
        "--host", "0.0.0.0", "--port", "8080",
        "--backpressure", str(queued),
        "--runtime-threads", "1", "--runtime-blocking-threads", "1",
        "--blocking-threads", "1" if asgi else "3", "--http", "1",
        "--http1-header-read-timeout", "30000", "--http1-buffer-size", "8192",
        *(["--no-ws", "itempage.mixed_asgi:application"] if asgi else ["itempage.wsgi:application"]),
    ]


if __name__ == "__main__":
    argv = command(os.environ)
    os.execvp(argv[0], argv)
