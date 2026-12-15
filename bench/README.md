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

Linux x86-64, 2 cores, gcc 13.3, rustc 1.97, Python 3.13, Hesychia `experimental` with release builds in `-O2` and the 64-bit bounds check. Median seconds; the last line is the geometric mean of each language's time divided by C's.

| Program | C | C++ | Rust | Hesychia | Python |
| --- | ---: | ---: | ---: | ---: | ---: |
| `fib` | 0.066 | 0.069 | 0.127 | 0.156 | 3.810 |
| `sieve` | 0.198 | 0.142 | 0.209 | 0.205 | 3.576 |
| `mandel` | 0.399 | 0.395 | 0.401 | 0.352 | 11.413 |
| `matmul` | 0.027 | 0.018 | 0.020 | 0.046 | 4.935 |
| `hashmap` | 0.136 | 0.340 | 0.141 | 0.245 | 0.746 |
| `sort` | 0.139 | 0.101 | 0.033 | 0.705 | 0.494 |
| `strings` | 0.161 | 0.115 | 0.102 | 0.149 | 0.348 |
| **× C** | **1.00** | **0.94** | **0.81** | **1.63** | **15.63** |

A Hesychia release binary weighs about 14 KB, as a C one built for size does; Rust's, built for size and stripped, about 330 KB.

## Reading the numbers

- `mandel`, `sieve` and `strings` run at C's speed: floating-point loops, plain indexing and appends to a `str` compile to code as fast as C's.
- `fib` checks every `+` and `-` for overflow, in release builds too, which keeps gcc from reshaping the recursion as it does in C. Rust's release builds leave these checks out.
- `matmul` checks each `i * n + j` for overflow and steps its `range` loops through `hsy_range_next_size`; together they keep gcc from vectorizing the inner loop. Each `v[i]` is checked by one unsigned comparison (`hsy_index`).
- `sort` is a merge sort of positions followed by a permutation of the items, with indirect comparisons; C uses `qsort`, C++ `std::stable_sort`, Rust's stable `sort`.
- `hashmap` compares the `dict`, written in Hesychia and kept in insertion order, with an open-addressing table written by hand in C, `std::unordered_map` and Rust's `HashMap`.
