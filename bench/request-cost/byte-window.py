"""Supervise a byte window, including helpers orphaned by a stalled driver."""

import ctypes
import os
import select
import signal
import sys
import time


def window(command):
    PR_SET_CHILD_SUBREAPER = 36
    if ctypes.CDLL(None).prctl(PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) != 0:
        return 1
    end = time.monotonic() + 15
    pid = os.posix_spawn(command[0], command, os.environ, setpgroup=0,
                         file_actions=[(os.POSIX_SPAWN_OPEN, 0, os.devnull, os.O_RDONLY, 0)])
    result = 1
    try:
        while (left := end - time.monotonic()) > 0:
            if os.waitid(os.P_PID, pid, os.WEXITED | os.WNOHANG | os.WNOWAIT):
                result = 0
                break
            # EOF means cancellation or driver death, even during callgrind_control.
            if select.select([0], [], [], min(left, 0.05))[0]:
                break
    finally:
        # WNOWAIT reserves the group leader's ID until after the signal.
        os.killpg(pid, signal.SIGKILL)
        try:
            while True:
                child, status = os.wait()
                if child != pid or status != 0:
                    result = 1
        except ChildProcessError:
            pass
    return result


if __name__ == "__main__":
    sys.exit(window(sys.argv[1:]))
