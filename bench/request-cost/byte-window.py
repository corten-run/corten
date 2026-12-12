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
    # Refuse before spawning on kernels without the child inventory.
    if not os.access("/proc/thread-self/children", os.R_OK):
        return 1
    end = time.monotonic() + 15
    # Stay in the supervisor's detached group so Node can stop the entire
    # window even if this process stalls during spawn or cleanup.
    pid = os.posix_spawn(command[0], command, os.environ,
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
        # Kill only direct children, whose IDs cannot be reused before wait.
        # Each killed parent leaves its children here for the next pass.
        try:
            while True:
                with open("/proc/thread-self/children") as children:
                    for child in children.read().split():
                        os.kill(int(child), signal.SIGKILL)
                child, status = os.wait()
                if child != pid or status != 0:
                    result = 1
        except ChildProcessError:
            pass
    return result


if __name__ == "__main__":
    sys.exit(window(sys.argv[1:]))
