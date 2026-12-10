"""Controls for the compiled-alerts host network diagnostic."""

import json
import os
from pathlib import Path
import runpy
import socket
import struct
import unittest
from unittest.mock import patch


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
        self.assertEqual(events.snapshot(), {'startedAt': 1000, 'dropped': 1, 'events': []})

    def test_truncated_datagram_and_non_kernel_sender_are_not_evidence(self):
        events = record(1000)
        events.ingest(message(16), 1010, socket.MSG_TRUNC, 0)
        events.ingest(message(16), 1011, 0, 42)
        events.ingest(message(16) + message(4), 1012, 0, 0)
        self.assertEqual(events.snapshot(), {'startedAt': 1000, 'dropped': 3, 'events': []})

    def test_eviction_has_a_fixed_bound_and_counts_losses(self):
        events = record(1000, limit=2)
        events.ingest(message(16) + message(20), 1010, 0, 0)
        events.ingest(message(25, b'CANARY'), 1011, 0, 0)
        snapshot = events.snapshot()
        self.assertEqual(snapshot, {'startedAt': 1000, 'dropped': 1,
                                    'events': [[1010, 'address'], [1011, 'route']]})
        self.assertNotIn('CANARY', json.dumps(snapshot))

    def test_unavailable_socket_preserves_child_status_and_ignores_inherited_path(self):
        with patch.dict(os.environ, {module['LOG_ENV']: '/tmp/inherited-CANARY'}), \
                patch('socket.socket', side_effect=OSError('unavailable')), \
                patch('subprocess.call', return_value=17) as child:
            self.assertEqual(module['run'](['test-command', 'arg']), 17)
            child.assert_called_once()
            self.assertEqual(child.call_args.args, (['test-command', 'arg'],))
            self.assertEqual(child.call_args.kwargs['env'][module['LOG_ENV']], 'unavailable')


if __name__ == '__main__':
    unittest.main()
