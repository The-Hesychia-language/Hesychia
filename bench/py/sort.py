def main():
    M = (1 << 64) - 1
    n = 1_000_000
    v = []
    x = 42
    for _ in range(n):
        x = (x * 6364136223846793005 + 1442695040888963407) & M
        v.append(x >> 33)
    v.sort()
    print(v[0], v[n // 2], v[n - 1])


main()
