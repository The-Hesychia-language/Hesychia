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

C and C++ are built with `-O2`, Rust with `opt-level=3`, Hesychia with `hsy --release`, which compiles its C with `-Os`. "Hesychia (-O2)" is that same generated C (`--emit-c`) built with `-O2`, which separates the code the compiler writes from the release profile's size setting. Each time is the median of 7 runs of the whole process after one warm-up (Python: 3 runs); memory is the peak resident size, taken by `measure.c`.

## Results

Linux x86-64, 2 cores, gcc 13.3, rustc 1.97, Python 3.13, Hesychia `experimental` at 65095c7. Median seconds; the last line is the geometric mean of each language's time divided by C's.

| Program | C | C++ | Rust | Hesychia | Hesychia (-O2) | Python |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `fib` | 0.067 | 0.067 | 0.123 | 0.239 | 0.123 | 3.958 |
| `sieve` | 0.199 | 0.135 | 0.212 | 0.216 | 0.204 | 3.664 |
| `mandel` | 0.407 | 0.397 | 0.398 | 0.404 | 0.377 | 11.703 |
| `matmul` | 0.024 | 0.023 | 0.019 | 0.052 | 0.043 | 4.950 |
| `hashmap` | 0.136 | 0.307 | 0.143 | 0.340 | 0.235 | 0.775 |
| `sort` | 0.134 | 0.097 | 0.031 | 1.048 | 0.788 | 0.442 |
| `strings` | 0.169 | 0.115 | 0.107 | 0.253 | 0.175 | 0.318 |
| **× C** | **1.00** | **0.95** | **0.81** | **2.20** | **1.65** | **15.64** |

A Hesychia release binary weighs about 14 KB, as a C one built for size does; Rust's, built for size and stripped, about 330 KB.

## Reading the numbers

- `mandel` and `sieve` run at C's speed: floating-point loops and plain indexing compile to the same machine code.
- `fib` checks every `+` and `-` for overflow, in release builds too, which keeps gcc from reshaping the recursion as it does in C. Rust's release builds leave these checks out.
- `matmul` goes through `hsy_index` for each `v[i]`, a bounds check that compares in `__int128`, and `range` loops step through `hsy_range_next_size`; together they keep gcc from vectorizing the inner loop.
- `sort` is a merge sort of positions followed by a permutation of the items, with indirect comparisons; C uses `qsort`, C++ `std::stable_sort`, Rust's stable `sort`.
- `hashmap` compares the `dict`, written in Hesychia and kept in insertion order, with an open-addressing table written by hand in C, `std::unordered_map` and Rust's `HashMap`.
