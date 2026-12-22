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
| `fib` | 0.069 | 0.068 | 0.123 | 0.002 | 4.487 |
| `sieve` | 0.158 | 0.130 | 0.171 | 0.178 | 3.457 |
| `mandel` | 0.461 | 0.463 | 0.464 | 0.471 | 12.908 |
| `matmul` | 0.019 | 0.019 | 0.017 | 0.023 | 5.151 |
| `hashmap` | 0.119 | 0.251 | 0.121 | 0.163 | 0.788 |
| `sort` | 0.147 | 0.097 | 0.031 | 0.028 | 0.495 |
| `strings` | 0.179 | 0.108 | 0.117 | 0.177 | 0.380 |
| **× C** | **1.00** | **0.94** | **0.81** | **0.52** | **17.54** |

Hesychia's mean owes much to `fib`, which gcc all but removes (see below): without it, the mean is 0.84. Times drift from one series of runs to the next, C's own `sieve` from 0.16 s to 0.32 s.

A Hesychia release binary weighs about 14 KB, as a C one built for size does; Rust's, built for size and stripped, about 330 KB.

## Reading the numbers

- `mandel`, `sieve` and `strings` run at C's speed: floating-point loops, indexing and appending to a `str` compile to code as fast as C's.
- `sort` orders whole numbers by their bytes (a radix sort), without comparing them: five times as fast as C's `qsort`, and as fast as Rust's sort. Floats are merged without branches; other items are merged through their positions.
- `fib` does not measure calls here: `n - 1` and `n - 2` come after `if n < 2: return n`, so they are written without overflow checks, and the two calls one after the other, in the order of the language; gcc then works out nearly all of the recursion while compiling it. With clang, which does not, `fib(45)` takes 5.7 s.
- `matmul` runs its inner loop at C's speed: the compiler checks `c[i * n + j]` and `b[k * n + j]` once before the loop, for every `j`, and writes the loop twice, without checks for when that passes and as written for when it fails. The copy without checks carries `#pragma omp simd`, as its turns are independent, and gcc and clang compute four or more items at once. The rest of the gap is filling the matrices.
- `hashmap` compares the `dict`, written in Hesychia and kept in insertion order (an extra step from slot to entry), with an open-addressing table written by hand in C, `std::unordered_map` and Rust's `HashMap`.
