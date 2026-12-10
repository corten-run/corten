"""Controls for the compiled-alerts host network diagnostic."""

import json
import os
from pathlib import Path
import runpy
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import unittest
from unittest.mock import Mock, patch


module = runpy.run_path(str(Path(__file__).with_name('ci-compiled-alert-network-events.py')))
parse = module['event_kinds']
record = module['Recorder']


def message(kind, body=b''):
    size = 16 + len(body)
    return struct.pack('=IHHII', size, kind, 0, 0, 0) + body + b'\0' * (-size % 4)


class SanitizedNetworkEvents(unittest.TestCase):
    def test_only_notification_kinds_escape(self):
        data = message(16, b'interface CANARY') + message(21, b'address CANARY!')
        data += message(99, b'unrecognized CANARY') + message(24, b'route CANARY')
        self.assertEqual(parse(data), ['link', 'address', 'route'])

    def test_malformed_record_discards_its_whole_datagram(self):
        events = record(1000)
        events.ingest(message(16) + message(20, b'abcd')[:-2], 1010, 0, 0)
        self.assertEqual(events.snapshot(), {'startedAt': 1000, 'received': 0, 'dropped': 1, 'events': []})

    def test_truncated_datagram_and_non_kernel_sender_are_not_evidence(self):
        events = record(1000)
        events.ingest(message(16), 1010, socket.MSG_TRUNC, 0)
        events.ingest(message(16), 1011, 0, 42)
        events.ingest(message(16) + message(4), 1012, 0, 0)
        self.assertEqual(events.snapshot(), {'startedAt': 1000, 'received': 0, 'dropped': 3, 'events': []})

    def test_eviction_has_a_fixed_bound_and_counts_losses(self):
        events = record(1000, limit=2)
        events.ingest(message(16) + message(20), 1010, 0, 0)
        events.ingest(message(25, b'CANARY'), 1011, 0, 0)
        snapshot = events.snapshot()
        self.assertEqual(snapshot, {'startedAt': 1000, 'received': 3, 'dropped': 1,
                                    'events': [[1010, 'address'], [1011, 'route']]})
        self.assertNotIn('CANARY', json.dumps(snapshot))

    def test_publication_does_not_certify_that_queued_notifications_were_read(self):
        cutoff = 1100
        # Both notifications are already queued at the cutoff. Only the first is
        # read by then, even though the first snapshot is published after it.
        queued = [message(16), message(24)]
        stop = threading.Event()
        source = Mock()
        def read(_size):
            data = queued.pop(0)
            if not queued:
                stop.set()
            return data, [], 0, (0, 0)
        source.recvmsg.side_effect = read
        snapshots = []
        time_namespace = 'time:[12]'
        watch = module['watch']
        with patch.dict(watch.__globals__, {
            'now_ms': Mock(side_effect=[cutoff, cutoff + 1, cutoff + 2, cutoff + 3]),
            'publish': lambda _path, snapshot: snapshots.append(snapshot),
        }), patch('time.monotonic', side_effect=[0, 0.2, 0.4]):
            watch(source, None, record(1000), stop, time_namespace)
        self.assertEqual(snapshots, [
            {'startedAt': 1000, 'publishedAt': 1101, 'received': 1, 'dropped': 0,
             'events': [[1100, 'link']], 'overflow': False, 'timeNamespace': time_namespace},
            {'startedAt': 1000, 'publishedAt': 1103, 'received': 2, 'dropped': 0,
             'events': [[1100, 'link'], [1102, 'route']], 'overflow': False, 'timeNamespace': time_namespace},
        ])

    @unittest.skipUnless(sys.platform == 'linux', 'requires the Linux netlink listener and Node reader')
    def test_real_wrapper_publishes_a_snapshot_the_node_reader_accepts(self):
        self.check_real_wrapper(expect_link=False)

    @unittest.skipUnless(sys.platform == 'linux' and os.environ.get('CORTEN_ALERT_TEST_PARENT_NET'),
                         'requires the isolated CI network namespace')
    def test_real_link_notification_survives_to_the_node_receipt(self):
        self.assertRegex(os.environ['CORTEN_ALERT_TEST_PARENT_NET'], r'^net:\[\d+\]$')
        self.assertNotEqual(os.readlink('/proc/self/ns/net'), os.environ['CORTEN_ALERT_TEST_PARENT_NET'])
        self.assertEqual([name for _, name in socket.if_nameindex()], ['lo'])
        self.check_real_wrapper(expect_link=True)

    def check_real_wrapper(self, expect_link):
        script = Path(__file__).resolve().with_name('ci-compiled-alert-network-events.py')
        child = """
            import assert from 'node:assert/strict';
            import { execFileSync } from 'node:child_process';
            import { EventEmitter } from 'node:events';
            import { setTimeout as delay } from 'node:timers/promises';
            import { hostNetworkReader, observeHydration } from './bench/fullstack/apps/gin/hydration-diagnostics.mjs';
            const expectLink = process.argv[1] === 'link';
            const read = hostNetworkReader();
            const snapshot = JSON.parse(await read());
            assert.ok(Number.isSafeInteger(snapshot.startedAt));
            assert.ok(Number.isSafeInteger(snapshot.publishedAt) && snapshot.publishedAt >= snapshot.startedAt);
            assert.ok(Number.isSafeInteger(snapshot.received) && snapshot.received >= snapshot.events.length);
            assert.ok(Array.isArray(snapshot.events));
            assert.equal(typeof snapshot.overflow, 'boolean');
            const page = new EventEmitter();
            page.evaluate = async () => undefined;
            let receipt;
            const observer = observeHydration(page, {
                artifactPath: 'unused.json', app: 'gin', source: 'fixture', profile: 'matched',
                hostNetworkEvents: read, log() {},
                async write(_path, text) { receipt = JSON.parse(text).hostNetwork; },
            });
            const original = new Error('page.goto: net::ERR_NETWORK_CHANGED');
            await assert.rejects(observer.goto(async () => {
                if (expectLink) {
                    assert.equal(snapshot.received, 0);
                    execFileSync('/usr/sbin/ip', ['link', 'set', 'dev', 'lo', 'up'], { timeout: 1000 });
                    const deadline = performance.now() + 1500;
                    while (performance.now() < deadline) {
                        if (JSON.parse(await read()).events.some(([, kind]) => kind === 'link')) throw original;
                        await delay(20);
                    }
                    assert.fail('no real link notification was published');
                }
                throw original;
            }), error => error === original);
            assert.equal(receipt.history, 'best-effort');
            assert.equal(receipt.timestampSource, 'listener-receive');
            if (expectLink) assert.ok(receipt.events.some(event => event.kind === 'link' && event.ms >= 0));
            process.stdout.write(process.env.COMPILED_ALERTS_HOST_NETWORK_LOG);
            process.exitCode = 17;
        """
        env = {**os.environ, module['LOG_ENV']: '/tmp/ignored-inherited-path'}
        node = os.environ['CORTEN_ALERT_TEST_NODE'] if expect_link else 'node'
        result = subprocess.run([sys.executable, '-B', str(script), node, '--input-type=module', '--eval', child,
                                 'link' if expect_link else 'passive'],
                                cwd=script.parents[1], env=env, capture_output=True, text=True, timeout=10)
        self.assertEqual(result.returncode, 17, result.stderr)
        self.assertRegex(result.stdout, r'^/tmp/corten-alert-net-[a-z0-9_]{8}/network\.json$')
        self.assertFalse(Path(result.stdout).parent.exists())

    def test_unavailable_socket_preserves_child_status_and_ignores_inherited_path(self):
        family, protocol = object(), object()
        directory = tempfile.TemporaryDirectory()
        with directory, patch('tempfile.TemporaryDirectory', return_value=directory), \
                patch.dict(os.environ, {module['LOG_ENV']: '/tmp/inherited-CANARY'}), \
                patch.multiple(socket, AF_NETLINK=family, NETLINK_ROUTE=protocol, create=True), \
                patch('socket.socket', side_effect=OSError('unavailable')) as open_socket, \
                patch('subprocess.call', return_value=17) as child:
            self.assertEqual(module['run'](['test-command', 'arg']), 17)
            open_socket.assert_called_once_with(family, socket.SOCK_RAW, protocol)
            child.assert_called_once()
            self.assertEqual(child.call_args.args, (['test-command', 'arg'],))
            self.assertEqual(child.call_args.kwargs['env'][module['LOG_ENV']], 'unavailable')


if __name__ == '__main__':
    unittest.main()
