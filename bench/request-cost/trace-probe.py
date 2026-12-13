"""Own one Linux strace session, including the traced probe."""

import ctypes
import os
import select
import signal
import socket
import sys


def guard():
    # strace stops its fork child *before* attaching, so neither EXITKILL
    # nor a launcher exec'd by that child could protect the initial stop.
    # Only the supervisor holds the other end. Kill our own group on EOF,
    # never a group looked up after losing its leader.
    # Run any other way, group 0 could be whoever started us: act only as
    # the leader of our own group, on a Unix socket for stdin.
    if os.getpgrp() != os.getpid():
        return 1
    try:
        with socket.socket(fileno=os.dup(0)) as end:
            if end.family != socket.AF_UNIX:
                return 1
    except OSError:
        return 1
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
    os.write(0, b"r")
    if os.read(0, 1) != b"d":
        os.killpg(0, signal.SIGKILL)


def supervise(log, probe):
    # Reap the probe too if we have to kill its tracer.
    PR_SET_CHILD_SUBREAPER = 36
    if ctypes.CDLL(None).prctl(PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) != 0:
        raise RuntimeError("cannot adopt the probe")
    # Don't inherit auto-reaping: we rely on IDs staying ours until wait.
    signal.signal(signal.SIGCHLD, signal.SIG_DFL)
    if not os.access("/proc/thread-self/children", os.R_OK):
        return 1
    owner, peer = socket.socketpair()
    with peer:
        leader = os.posix_spawn(sys.executable, [sys.executable, "-I", __file__, "--guard"],
                                os.environ, setpgroup=0,
                                file_actions=[(os.POSIX_SPAWN_DUP2, peer.fileno(), 0)])
    try:
        with owner:
            if owner.recv(1) != b"r":
                return 1
            result = trace(log, probe, leader)
            if result == 0:
                owner.sendall(b"d")
    finally:
        _, status = os.waitpid(leader, 0)
    return result if status == 0 else 1


def trace(log, probe, leader):
    # Keep strace itself as our child: -D would fork away from the death
    # signal armed by --exec. The tracer in turn owns the probe via EXITKILL.
    launcher = os.path.join(os.path.dirname(__file__), "byte-window.py")
    args = [sys.executable, "-I", launcher, "--exec", str(os.getpid()),
            "strace", "-I", "3", "-f", "-q", "--kill-on-exit", "-e", "raw=all",
            "-e", "signal=none", "-o", log, *probe]
    tracer = os.posix_spawn(sys.executable, args, os.environ, setpgroup=leader,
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
            os.killpg(leader, signal.SIGTERM)
    except (OSError, ValueError):
        cancelled = True
        os.killpg(leader, signal.SIGKILL)
    # strace returns the tracee's status. Any adopted child means that
    # strace did not finish the job itself, even if it exited successfully.
    _, status = os.waitpid(tracer, 0)
    while True:
        # Leave the guard in place through cleanup. As in byte-window.py,
        # stop only direct, unreaped children, including newly adopted ones.
        with open("/proc/thread-self/children") as children:
            adopted = [pid for pid in map(int, children.read().split()) if pid != leader]
        if not adopted:
            break
        cancelled = True
        for child in adopted:
            os.kill(child, signal.SIGKILL)
        for child in adopted:
            os.waitpid(child, 0)
    if cancelled or pid is None or status != 0:
        return 1
    with open(log + ".pid", "x") as receipt:
        print(pid, file=receipt)
    return 0


if __name__ == "__main__":
    if sys.argv[1] == "--guard":
        sys.exit(guard())
    sys.exit(supervise(sys.argv[1], sys.argv[2:]))
