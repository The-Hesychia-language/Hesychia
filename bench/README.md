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
| `fib` | 0.057 | 0.063 | 0.121 | 0.153 | 3.697 |
| `sieve` | 0.202 | 0.120 | 0.213 | 0.204 | 3.491 |
| `mandel` | 0.395 | 0.364 | 0.397 | 0.395 | 11.398 |
| `matmul` | 0.019 | 0.020 | 0.018 | 0.033 | 4.712 |
| `hashmap` | 0.133 | 0.318 | 0.152 | 0.170 | 0.801 |
| `sort` | 0.134 | 0.097 | 0.031 | 0.128 | 0.464 |
| `strings` | 0.162 | 0.110 | 0.100 | 0.171 | 0.339 |
| **× C** | **1.00** | **0.96** | **0.86** | **1.30** | **16.67** |

A Hesychia release binary weighs about 14 KB, as a C one built for size does; Rust's, built for size and stripped, about 330 KB.

## Reading the numbers

- `mandel`, `sieve`, `sort` and `strings` run at C's speed: floating-point loops, indexing, sorting numbers and appending to a `str` compile to code as fast as C's. `sort` merges numbers as values, like C's `qsort` but stable; Rust's sort is faster still on numbers.
- `fib` checks every `+` and `-` for overflow, in release builds too, which keeps gcc from reshaping the recursion as it does in C. Rust's release builds leave these checks out.
- `matmul` runs its inner loop without bounds checks: the compiler checks `c[i * n + j]` and `b[k * n + j]` once before the loop, for every `j`, and writes the loop twice, without checks for when that passes and as written for when it fails. The rest of the gap is C's freedom to keep `c.data` in a register, which the generated code does not give gcc.
- `hashmap` compares the `dict`, written in Hesychia and kept in insertion order (an extra step from slot to entry), with an open-addressing table written by hand in C, `std::unordered_map` and Rust's `HashMap`.
