"""TURCH benchmark suite: interpreter vs VM, plus compilation time.

Usage: python benchmarks/run_bench.py [--runs N]
Requires a release build: cargo build --release

Uses only the Python standard library. Each case runs `N` times and the
median is reported; process startup is included.
"""

import argparse
import os
import platform
import statistics
import subprocess
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TURCH = os.path.join(
    ROOT, "target", "release", "turch.exe" if os.name == "nt" else "turch"
)

# (name, file, supported by the VM)
WORKLOADS = [
    ("empty", "empty.turch", True),
    ("loop_1m", "loop_1m.turch", True),
    ("calls_100k", "calls_100k.turch", True),
    ("fib_25", "fib_25.turch", True),
    ("structs_100k", "structs_100k.turch", False),
    ("foreach_100k", "foreach_100k.turch", False),
]


def measure(command, runs):
    times = []
    for _ in range(runs):
        start = time.perf_counter()
        subprocess.run(
            command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True
        )
        times.append((time.perf_counter() - start) * 1000)
    return statistics.median(times)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runs", type=int, default=7, help="repetitions per case")
    args = parser.parse_args()
    if not os.path.exists(TURCH):
        sys.exit(f"missing release binary: {TURCH} (run cargo build --release)")

    rows = []
    for name, file, vm_supported in WORKLOADS:
        path = os.path.join(ROOT, "benchmarks", file)
        interpreter = measure([TURCH, "run", path], args.runs)
        vm = "-"
        if vm_supported:
            vm = f"{measure([TURCH, 'run', '--vm', path], args.runs):.1f}"
        rows.append((name, f"{interpreter:.1f}", vm))

    version = subprocess.run(
        [TURCH, "version"], capture_output=True, text=True
    ).stdout.strip()
    print("# TURCH benchmark suite")
    print()
    print(
        f"{version} | {platform.system()} {platform.release()} | "
        f"{platform.machine()} | runs per case: {args.runs} (median, ms)"
    )
    print()
    print("| workload | interpreter | vm |")
    print("| --- | ---: | ---: |")
    for name, interpreter, vm in rows:
        print(f"| `{name}` | {interpreter} | {vm} |")

    with tempfile.TemporaryDirectory() as directory:
        generated = os.path.join(directory, "large.turch")
        with open(generated, "w", encoding="utf-8") as handle:
            for index in range(10000):
                handle.write(f"let v{index} = {index}\n")
        compilation = measure([TURCH, "check", generated], args.runs)
    print()
    print(f"Compilation (`turch check`, 10,000 statements): {compilation:.1f} ms")


if __name__ == "__main__":
    main()
