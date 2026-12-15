#!/usr/bin/env python3
"""Runs every benchmark, checks that all languages print the same result, writes results.json and\nprints the Markdown table of bench/README.md.

Time: median wall time of N runs after one warm-up (Python: 3 runs, no warm-up).
Memory: peak resident set size (ru_maxrss), measured by ./measure.
"""
import json, os, statistics, subprocess, sys, time

BENCHES = ["fib", "sieve", "mandel", "matmul", "hashmap", "sort", "strings"]
HERE = os.path.dirname(os.path.abspath(__file__))
BIN = os.path.join(HERE, "bin")
LANGS = {
    "C": lambda b: [f"{BIN}/c_{b}"],
    "C++": lambda b: [f"{BIN}/cpp_{b}"],
    "Rust": lambda b: [f"{BIN}/rs_{b}"],
    "Hesychia": lambda b: [f"{BIN}/hsy_{b}"],
    "Hesychia (-O2)": lambda b: [f"{BIN}/hsyO2_{b}"],
    "Python": lambda b: [sys.executable, f"{HERE}/py/{b}.py"],
}
RUNS = int(os.environ.get("RUNS", "7"))


def run_once(cmd):
    start = time.perf_counter()
    out = subprocess.run(cmd, stdout=subprocess.PIPE, check=True).stdout
    elapsed = time.perf_counter() - start
    return elapsed, out.decode().split()


def peak_rss(cmd):
    # Measured from a small C parent: a fork of this Python process would start at its size.
    return int(subprocess.run([f"{HERE}/measure", *cmd], stdout=subprocess.PIPE, check=True).stdout)


def main():
    results = {}
    for bench in BENCHES:
        results[bench] = {}
        reference = None
        for lang, cmd in LANGS.items():
            python = lang == "Python"
            if not python:
                run_once(cmd(bench))
            times = []
            rss = peak_rss(cmd(bench))
            for _ in range(3 if python else RUNS):
                t, out = run_once(cmd(bench))
                times.append(t)
                out = [f"{float(x):.1f}" if "." in x else x for x in out]
                reference = reference or out
                assert out == reference, (bench, lang, out, reference)
            results[bench][lang] = {"time": statistics.median(times), "rss_kb": rss}
            print(f"{bench:8} {lang:15} {statistics.median(times):8.3f}s {rss / 1024:7.1f} MB", flush=True)
    with open(os.path.join(HERE, "results.json"), "w") as f:
        json.dump(results, f, indent=2)
    print_table(results)


def print_table(results):
    # The Markdown table of bench/README.md: median seconds, and the geometric mean against C.
    langs = list(LANGS)
    print("\n| Program | " + " | ".join(langs) + " |")
    print("| --- |" + " ---: |" * len(langs))
    for bench, row in results.items():
        print(f"| `{bench}` | " + " | ".join(f"{row[l]['time']:.3f}" for l in langs) + " |")
    geo = [statistics.geometric_mean([results[b][l]["time"] / results[b]["C"]["time"] for b in results]) for l in langs]
    print("| **× C** | " + " | ".join(f"**{g:.2f}**" for g in geo) + " |")


if __name__ == "__main__":
    main()
