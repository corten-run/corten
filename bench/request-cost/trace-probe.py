"""Own one Linux strace -D session, including its reparented tracer."""

import ctypes
import os
import select
import signal
import sys


def supervise(log, probe):
    # strace -D leaves the probe as our child. Adopt the tracer too: neither
    # closing the probe's pipes nor its successful exit proves the trace is done.
    PR_SET_CHILD_SUBREAPER = 36
    if ctypes.CDLL(None).prctl(PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) != 0:
        raise RuntimeError("cannot adopt the tracer")
    args = ["strace", "-D", "-f", "-q", "--kill-on-exit", "-e", "raw=all",
            "-e", "signal=none", "-o", log, *probe]
    pid = os.posix_spawnp("strace", args, os.environ, setpgroup=0,
                          file_actions=[(os.POSIX_SPAWN_OPEN, 0, os.devnull, os.O_RDONLY, 0)])
    statuses = {}
    stopping = False
    try:
        while True:
            child, status = os.waitpid(-1, os.WNOHANG)
            if child:
                statuses[child] = status
                continue
            if not select.select([0], [], [], 0.05)[0]:
                continue
            # A normal stop asks only the probe to finish; keep listening for
            # cancellation through tracer shutdown. EOF also covers driver death.
            if os.read(0, 1) != b"s" or stopping:
                raise InterruptedError("trace cancelled")
            stopping = True
            if pid not in statuses:
                os.kill(pid, signal.SIGTERM)
    except ChildProcessError:
        pass  # No children left, including adopted ones.
    except OSError:
        os.killpg(pid, signal.SIGKILL)
        try:
            while True:
                os.wait()
        except ChildProcessError:
            return 1
    if not stopping or pid not in statuses or len(statuses) != 2 or any(statuses.values()):
        return 1
    with open(log + ".pid", "x") as receipt:
        print(pid, file=receipt)
    return 0


if __name__ == "__main__":
    sys.exit(supervise(sys.argv[1], sys.argv[2:]))
