def main():
    n = 30_000_000
    c = [False] * (n + 1)
    count = 0
    for i in range(2, n + 1):
        if not c[i]:
            count += 1
            for j in range(i * i, n + 1, i):
                c[j] = True
    print(count)


main()
