# Benchmarks

Seven small programs, each written in Hesychia, C, C++, Rust and Python with the same algorithm and the same output, which `run.py` checks across languages:

| Program | Measures |
| --- | --- |
| `fib` | Recursive calls and integer arithmetic: `fib(38)` |
| `sieve` | Indexing a `vector[bool]`: the primes up to 30 million |
| `mandel` | Floating-point loops: a 1500×1500 Mandelbrot set, 200 iterations |
| `matmul` | Indexing `vector[f64]` in nested loops: a 400×400 matrix product |
| `hashmap` | `dict[u64, u64]`: 1 million insertions, 2 million lookups |
| `sort` | `vector.sort()` on 1 million `u64` |
| `strings` | `str +=` with an f-string, 3 million times |

```sh
bootstrap/build.sh      # hsy, used by default from there
bench/build.sh          # every program into bench/bin/; HSY=... picks another compiler
python3 bench/run.py    # times, memory, and the table below
```

C, C++ and Hesychia (`hsy --release`) are built with `-O2`, Rust with `opt-level=3`. Each time is the median of 7 runs of the whole process after one warm-up (Python: 3 runs); memory is the peak resident size, taken by `measure.c`.

## Results

Linux x86-64, 2 cores, gcc 13.3, rustc 1.97, Python 3.13, Hesychia `experimental`. Median seconds of 15 runs (`RUNS=15`), as this machine's times drift by up to 20 % between runs; the last line is the geometric mean of each language's time divided by C's.

| Program | C | C++ | Rust | Hesychia | Python |
| --- | ---: | ---: | ---: | ---: | ---: |
| `fib` | 0.056 | 0.055 | 0.102 | 0.133 | 3.313 |
| `sieve` | 0.187 | 0.131 | 0.256 | 0.171 | 3.320 |
| `mandel` | 0.334 | 0.343 | 0.334 | 0.345 | 10.931 |
| `matmul` | 0.019 | 0.019 | 0.019 | 0.024 | 4.450 |
| `hashmap` | 0.163 | 0.586 | 0.185 | 0.226 | 0.896 |
| `sort` | 0.115 | 0.089 | 0.046 | 0.140 | 0.741 |
| `strings` | 0.139 | 0.095 | 0.086 | 0.152 | 0.294 |
| **× C** | **1.00** | **1.04** | **0.94** | **1.26** | **17.88** |

A Hesychia release binary weighs about 14 KB, as a C one built for size does; Rust's, built for size and stripped, about 330 KB.

## Reading the numbers

- `mandel`, `sieve`, `sort` and `strings` run at C's speed: floating-point loops, indexing, sorting numbers and appending to a `str` compile to code as fast as C's. `sort` merges numbers as values, like C's `qsort` but stable; Rust's sort is faster still on numbers.
- `fib` checks every `+` and `-` for overflow, in release builds too, which keeps gcc from reshaping the recursion as it does in C. Rust's release builds leave these checks out.
- `matmul` runs its inner loop at C's speed: the compiler checks `c[i * n + j]` and `b[k * n + j]` once before the loop, for every `j`, and writes the loop twice, without checks for when that passes and as written for when it fails. The copy without checks carries `#pragma omp simd`, as its turns are independent, and gcc and clang compute four or more items at once. The rest of the gap is filling the matrices.
- `hashmap` compares the `dict`, written in Hesychia and kept in insertion order (an extra step from slot to entry), with an open-addressing table written by hand in C, `std::unordered_map` and Rust's `HashMap`.
