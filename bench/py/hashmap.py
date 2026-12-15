def main():
    M = (1 << 64) - 1
    d = {}
    x = 42
    for i in range(1_000_000):
        x = (x * 6364136223846793005 + 1442695040888963407) & M
        d[(x >> 33) % 2_000_000] = i
    hits = sum(1 for k in range(2_000_000) if k in d)
    print(len(d), hits)


main()
