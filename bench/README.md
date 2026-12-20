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

Linux x86-64, 2 cores, gcc 13.3, rustc 1.97, Python 3.13, Hesychia `experimental`. Median seconds of 21 runs (`RUNS=21`); the last line is the geometric mean of each language's time divided by C's.

| Program | C | C++ | Rust | Hesychia | Python |
| --- | ---: | ---: | ---: | ---: | ---: |
| `fib` | 0.055 | 0.054 | 0.126 | 0.015 | 3.348 |
| `sieve` | 0.316 | 0.125 | 0.205 | 0.193 | 3.952 |
| `mandel` | 0.338 | 0.336 | 0.359 | 0.335 | 10.499 |
| `matmul` | 0.017 | 0.017 | 0.015 | 0.020 | 4.394 |
| `hashmap` | 0.127 | 0.313 | 0.138 | 0.176 | 0.792 |
| `sort` | 0.116 | 0.082 | 0.027 | 0.109 | 0.418 |
| `strings` | 0.143 | 0.097 | 0.087 | 0.148 | 0.303 |
| **× C** | **1.00** | **0.90** | **0.81** | **0.82** | **16.20** |

From one series of runs to the next, Hesychia's geometric mean moves between 0.8 and 1.0 times C's: this machine's times drift, C's own `sieve` from 0.19 s to 0.32 s.

A Hesychia release binary weighs about 14 KB, as a C one built for size does; Rust's, built for size and stripped, about 330 KB.

## Reading the numbers

- `mandel`, `sieve`, `sort` and `strings` run at C's speed: floating-point loops, indexing, sorting numbers and appending to a `str` compile to code as fast as C's. `sort` merges numbers as values, stable, as fast as C's `qsort`; Rust's sort, made for numbers, is faster still.
- `fib` runs faster than C's: `n - 1` and `n - 2` come after `if n < 2: return n`, so the compiler writes them without overflow checks; gcc then compiles this recursion to faster code than the C version's. The sum `fib(n - 1) + fib(n - 2)` keeps its check.
- `matmul` runs its inner loop at C's speed: the compiler checks `c[i * n + j]` and `b[k * n + j]` once before the loop, for every `j`, and writes the loop twice, without checks for when that passes and as written for when it fails. The copy without checks carries `#pragma omp simd`, as its turns are independent, and gcc and clang compute four or more items at once. The rest of the gap is filling the matrices.
- `hashmap` compares the `dict`, written in Hesychia and kept in insertion order (an extra step from slot to entry), with an open-addressing table written by hand in C, `std::unordered_map` and Rust's `HashMap`.
