def main():
    s = ""
    for i in range(3_000_000):
        s += f"item-{i};"
    print(len(s))


main()
