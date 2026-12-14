"""Launch the Mixed ASGI app, keeping the matched server limits opt-in."""
import os

from start_matched import command


if __name__ == "__main__":
    if os.environ.get("PROFILE") == "matched":
        argv = command(os.environ, asgi=True)
    else:
        argv = ["granian", "--interface", "asgi", "--host", "0.0.0.0", "--port", "8080",
                "--no-ws", "itempage.mixed_asgi:application"]
    os.execvp(argv[0], argv)
