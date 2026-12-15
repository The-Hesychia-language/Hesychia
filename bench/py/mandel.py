def main():
    sz, mx = 1500, 200
    inside = 0
    for py in range(sz):
        ci = 2.0 * py / sz - 1.0
        for px in range(sz):
            cr = 2.5 * px / sz - 2.0
            zr = zi = 0.0
            k = 0
            while k < mx and zr * zr + zi * zi <= 4.0:
                zr, zi = zr * zr - zi * zi + cr, 2.0 * zr * zi + ci
                k += 1
            if k == mx:
                inside += 1
    print(inside)


main()
