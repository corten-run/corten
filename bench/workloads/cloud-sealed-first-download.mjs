import assert from "node:assert/strict";
import { idleArchiveScript } from "./cloud-sealed-collection.mjs";

// Keep the measured archive-check generator unchanged. Only r207's approved
// successor substitutes the execution of a packer for the exact bytes it checked.
export function firstDownloadArchiveScript(state, bootId, unitSha256, packSha256) {
  assert.match(packSha256, /^[a-f0-9]{64}$/);
  const script = idleArchiveScript(state, bootId, unitSha256, { pack: true, completedOnly: true });
  const [before, after, extra] = script.split("timeout 600 /bin/bash /bench/pack.sh; fi");
  assert.ok(before && after && extra === undefined, "fixed terminal packing command required");
  return `${before}/usr/bin/python3 -I - <<'CORTEN_PACK'
import hashlib, os, stat, subprocess
fd = os.open('/bench/pack.sh', os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
with os.fdopen(fd, 'rb') as packer:
    info = os.fstat(packer.fileno())
    assert stat.S_ISREG(info.st_mode) and 0 < info.st_size <= 1024 * 1024
    script = packer.read(1024 * 1024 + 1)
assert len(script) == info.st_size and hashlib.sha256(script).hexdigest() == '${packSha256}'
subprocess.run(['/usr/bin/timeout', '600', '/bin/bash', '-s'], input=script, check=True)
CORTEN_PACK
fi${after}`;
}
