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

Linux x86-64, 2 cores, gcc 13.3, rustc 1.97, Python 3.13, Hesychia `experimental`. Median seconds; the last line is the geometric mean of each language's time divided by C's.

| Program | C | C++ | Rust | Hesychia | Python |
| --- | ---: | ---: | ---: | ---: | ---: |
| `fib` | 0.065 | 0.066 | 0.120 | 0.121 | 3.320 |
| `sieve` | 0.194 | 0.135 | 0.165 | 0.195 | 3.308 |
| `mandel` | 0.352 | 0.332 | 0.388 | 0.310 | 11.155 |
| `matmul` | 0.021 | 0.021 | 0.018 | 0.043 | 4.563 |
| `hashmap` | 0.130 | 0.277 | 0.110 | 0.167 | 0.721 |
| `sort` | 0.127 | 0.096 | 0.031 | 0.129 | 0.479 |
| `strings` | 0.166 | 0.109 | 0.098 | 0.166 | 0.340 |
| **× C** | **1.00** | **0.95** | **0.79** | **1.24** | **15.92** |

A Hesychia release binary weighs about 14 KB, as a C one built for size does; Rust's, built for size and stripped, about 330 KB.

## Reading the numbers

- `mandel`, `sieve`, `sort` and `strings` run at C's speed: floating-point loops, indexing, sorting numbers and appending to a `str` compile to code as fast as C's. `sort` merges numbers as values, like C's `qsort` but stable; Rust's sort is faster still on numbers.
- `fib` checks every `+` and `-` for overflow, in release builds too, which keeps gcc from reshaping the recursion as it does in C. Rust's release builds leave these checks out; its time is Hesychia's.
- `matmul` checks each `i * n + j` for overflow and each `v[i * n + j]` against the length: the compiler leaves out bounds checks for `v[i]` in `for i in range(len(v))` only, so this loop keeps them, and gcc does not vectorize it.
- `hashmap` compares the `dict`, written in Hesychia and kept in insertion order (an extra step from slot to entry), with an open-addressing table written by hand in C, `std::unordered_map` and Rust's `HashMap`.
