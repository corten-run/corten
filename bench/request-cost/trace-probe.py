"""Own one Linux strace session, including the traced probe."""

import ctypes
import os
import select
import signal
import sys


def supervise(log, probe):
    # Reap the probe too if we have to kill its tracer.
    PR_SET_CHILD_SUBREAPER = 36
    if ctypes.CDLL(None).prctl(PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) != 0:
        raise RuntimeError("cannot adopt the probe")
    # Don't inherit auto-reaping: we rely on IDs staying ours until wait.
    signal.signal(signal.SIGCHLD, signal.SIG_DFL)
    if not os.access("/proc/thread-self/children", os.R_OK):
        return 1
    # Keep strace itself as our child: -D would fork away from the death
    # signal armed by --exec. The tracer in turn owns the probe via EXITKILL.
    launcher = os.path.join(os.path.dirname(__file__), "byte-window.py")
    args = [sys.executable, "-I", launcher, "--exec", str(os.getpid()),
            "strace", "-I", "3", "-f", "-q", "--kill-on-exit", "-e", "raw=all",
            "-e", "signal=none", "-o", log, *probe]
    tracer = os.posix_spawn(sys.executable, args, os.environ, setpgroup=0,
                           file_actions=[(os.POSIX_SPAWN_OPEN, 0, os.devnull, os.O_RDONLY, 0)])
    pid = None
    cancelled = False
    try:
        # Keep the group leader unreaped until after the last possible signal.
        while not os.waitid(os.P_PID, tracer, os.WEXITED | os.WNOHANG | os.WNOWAIT):
            if not select.select([0], [], [], 0.05)[0]:
                continue
            # EOF also covers driver death.
            if os.read(0, 1) != b"s" or pid is not None:
                raise InterruptedError("trace cancelled")
            # Record the sole tracee independently of the trace. Never use
            # this sampled PID as a signal target. -I 3 blocks TERM in strace
            # while the probe handles it and finishes its trace normally.
            with open(f"/proc/{tracer}/task/{tracer}/children") as children:
                pid, = map(int, children.read().split())
            os.killpg(tracer, signal.SIGTERM)
    except (OSError, ValueError):
        cancelled = True
        os.killpg(tracer, signal.SIGKILL)
    # strace returns the tracee's status. Any adopted child means that
    # strace did not finish the job itself, even if it exited successfully.
    _, status = os.waitpid(tracer, 0)
    try:
        while True:
            # The group leader is gone. As in byte-window.py, stop only
            # direct, unreaped children, including any newly adopted ones.
            with open("/proc/thread-self/children") as children:
                for child in children.read().split():
                    os.kill(int(child), signal.SIGKILL)
            os.wait()
            cancelled = True
    except ChildProcessError:
        pass
    if cancelled or pid is None or status != 0:
        return 1
    with open(log + ".pid", "x") as receipt:
        print(pid, file=receipt)
    return 0


if __name__ == "__main__":
    sys.exit(supervise(sys.argv[1], sys.argv[2:]))
