"""The folds of a page tag, worked out from the UMAC paper's definition (NHT, section 5) alone."""
import hashlib
M = 2**64
KEY = [0x9E3779B97F4A7C15 * (i + 1) % M for i in range(130)]
def body(n): return bytes((31 * i + 7 * (i // 256) + 1) % 256 for i in range(n))
def nh(words, key): return sum((words[i] + key[i]) % M * ((words[i + 1] + key[i + 1]) % M) for i in range(0, len(words), 2)) % 2**128
def folds(data):
    out = b""
    for at in range(0, len(data), 1024):
        block = data[at:at + 1024]
        block += bytes(-len(block) % 16)
        words = [int.from_bytes(block[i:i + 8], "little") for i in range(0, len(block), 8)]
        for t in (0, 1):
            out += nh(words, KEY[2 * t:]).to_bytes(16, "little")
    return out
for n in (1024, 1025, 1033, 1040, 2048, 2049, 12077):
    print(n, hashlib.sha256(folds(body(n))).hexdigest()[:32])
print("folds of 1024:", folds(body(1024)).hex())
print("folds of 1025, second block:", folds(body(1025))[32:].hex())
print("folds of 1033, second block:", folds(body(1033))[32:].hex())
print("folds of 1040, second block:", folds(body(1040))[32:].hex())
f = folds(body(12077)); print("folds of 12077, last block:", f[-32:].hex(), len(f))
