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
# Every value `a_block_folds_to_the_two_passes_of_the_umac_paper` expects: blocks of the 12,077-byte body.
whole = body(12077)
for at, end in ((0, 1024), (1024, 1025), (1024, 1033), (1024, 1040), (1024, 2048), (2048, 2049), (11264, 12077)):
    print(f"{at}..{end} {folds(whole[at:end]).hex()}")
# The start of the SHA-256 of all of a body's folds, by which a separate agent's own vectors were compared.
for n in (1024, 1025, 1033, 1040, 2048, 2049, 12077):
    print(n, hashlib.sha256(folds(body(n))).hexdigest()[:32])
