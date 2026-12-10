"""Run a compiled-alert browser check with a bounded Linux network diagnostic."""

from collections import deque
import errno
import json
import os
from pathlib import Path
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import time


# Linux rtnetlink.h: link, IPv4 address/route, IPv6 address/route multicast groups.
GROUPS = 1 | 0x10 | 0x40 | 0x100 | 0x400
KINDS = {16: 'link', 17: 'link', 20: 'address', 21: 'address', 24: 'route', 25: 'route'}
HEADER = struct.Struct('=IHHII')
MAX_EVENTS = 128
LOG_ENV = 'COMPILED_ALERTS_HOST_NETWORK_LOG'


def now_ms():
    return time.clock_gettime_ns(time.CLOCK_MONOTONIC) // 1_000_000


class NotificationOverrun(Exception):
    pass


def event_kinds(data):
    kinds = []
    offset = 0
    while offset < len(data):
        if len(data) - offset < HEADER.size:
            raise ValueError('short netlink header')
        size, kind, _, _, _ = HEADER.unpack_from(data, offset)
        if not HEADER.size <= size <= len(data) - offset:
            raise ValueError('invalid netlink message length')
        if kind == 4:  # NLMSG_OVERRUN
            raise NotificationOverrun
        if kind in KINDS:
            kinds.append(KINDS[kind])
        offset += (size + 3) & ~3
    return kinds


class Recorder:
    def __init__(self, started_at, limit=MAX_EVENTS):
        self.started_at = started_at
        self.dropped = 0
        self.received = 0
        self.overflow = False
        self.events = deque(maxlen=limit)

    def ingest(self, data, at, flags, sender):
        try:
            if flags & socket.MSG_TRUNC or sender != 0:
                raise ValueError('not an untruncated kernel notification')
            kinds = event_kinds(data)
        except NotificationOverrun:
            self.overflow = True
            return
        except ValueError:
            self.dropped += 1
            return
        self.dropped += max(0, len(self.events) + len(kinds) - self.events.maxlen)
        self.received += len(kinds)
        self.events.extend([at, kind] for kind in kinds)

    def snapshot(self):
        return {'startedAt': self.started_at, 'received': self.received,
                'dropped': min(self.dropped, 10**6), 'overflow': self.overflow, 'events': list(self.events)}


def publish(path, snapshot):
    stage = path.with_suffix('.stage')
    stage.write_text(json.dumps(snapshot, separators=(',', ':')), encoding='utf-8')
    stage.replace(path)


def watch(source, path, recorder, stop, time_namespace):
    last = time.monotonic()
    dirty = False
    try:
        while not stop.is_set():
            try:
                data, _, flags, sender = source.recvmsg(64 * 1024)
                # This is when we read the datagram, not when the kernel sent it.
                recorder.ingest(data, now_ms(), flags, sender[0])
                dirty = True
            except TimeoutError:
                pass
            except OSError as error:
                if error.errno != errno.ENOBUFS:
                    raise
                recorder.overflow = dirty = True
            current = time.monotonic()
            if (dirty and current - last >= 0.1) or current - last >= 1:
                publish(path, {**recorder.snapshot(), 'publishedAt': now_ms(), 'timeNamespace': time_namespace})
                last, dirty = current, False
    except OSError:
        # This is diagnostic only. A publication failure can leave an older snapshot behind.
        try:
            publish(path, {'unavailable': True})
        except OSError:
            pass


def run(argv):
    # Do not accept an inherited log path. This invocation owns the only file it gives Docker.
    env = os.environ.copy()
    env[LOG_ENV] = 'unavailable'
    try:
        directory = tempfile.TemporaryDirectory(prefix='corten-alert-net-', dir='/tmp', ignore_cleanup_errors=True)
    except OSError:
        return subprocess.call(argv, env=env)
    with directory:
        path = Path(directory.name) / 'network.json'
        try:
            source = socket.socket(socket.AF_NETLINK, socket.SOCK_RAW, socket.NETLINK_ROUTE)
        except OSError:
            return subprocess.call(argv, env=env)
        with source:
            try:
                time_namespace = os.readlink('/proc/self/ns/time')
                source.bind((0, GROUPS))
                source.settimeout(0.1)
                recorder = Recorder(now_ms())
                publish(path, {**recorder.snapshot(), 'publishedAt': now_ms(), 'timeNamespace': time_namespace})
                stop = threading.Event()
                worker = threading.Thread(target=watch, args=(source, path, recorder, stop, time_namespace), daemon=True)
                worker.start()
            except (OSError, RuntimeError):
                return subprocess.call(argv, env=env)
            env[LOG_ENV] = str(path)
            try:
                return subprocess.call(argv, env=env)
            finally:
                stop.set()
                worker.join(0.25)


if __name__ == '__main__':
    if len(sys.argv) < 2:
        sys.exit('usage: ci-compiled-alert-network-events.py COMMAND [ARG ...]')
    status = run(sys.argv[1:])
    sys.exit(status if status >= 0 else 128 - status)
