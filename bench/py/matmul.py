def main():
    n = 400
    a = [(i % 7) * 0.5 for i in range(n * n)]
    b = [(i % 5) * 0.25 for i in range(n * n)]
    c = [0.0] * (n * n)
    for i in range(n):
        for k in range(n):
            aik = a[i * n + k]
            for j in range(n):
                c[i * n + j] += aik * b[k * n + j]
    print(f"{sum(c):.1f}")


main()
