#!/usr/bin/env python3
"""Run chunk-size scenarios for both Rust and Python, save scenario results."""

import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RUST_BIN = ROOT / "target" / "release" / "data_conveer.exe"
PY_SCRIPT = ROOT / "benchmark_python_script.py"

CHUNK_SIZES = [10_000, 100_000, 1_000_000]


def run_cmd(cmd, env_extra):
    env = os.environ.copy()
    env.update(env_extra)
    res = subprocess.run(cmd, capture_output=True, text=True, cwd=ROOT, env=env)
    return res.stdout


def parse_report(text):
    data = {}
    for key, pat in (
        ("elapsed_s", r"elapsed:\s*([\d.]+)s"),
        ("throughput_rows_s", r"throughput\s+([\d,]+)\s+rows/s"),
        ("rows", r"rows:\s+(\d+)"),
        ("chunks", r"chunks:\s+(\d+)"),
    ):
        m = re.search(pat, text)
        if m:
            val = m.group(1)
            data[key] = int(val.replace(",", "")) if key in ("throughput_rows_s", "rows", "chunks") else float(val)
    for stage in ("read", "process", "write", "merge", "cleanup", "other"):
        m = re.search(rf"{stage}\s+([\d.]+)ms", text)
        if m:
            data[f"{stage}_ms"] = float(m.group(1))
    return data


def main():
    results = []
    for cs in CHUNK_SIZES:
        env = {"DATA_CONVEER_CHUNK_SIZE": str(cs)}
        # Rust
        out = run_cmd([str(RUST_BIN)], env)
        r = parse_report(out)
        r["implementation"] = "rust"
        r["chunk_size"] = cs
        results.append(r)
        print(f"Rust   chunk={cs:<7} elapsed={r.get('elapsed_s')}s thr={r.get('throughput_rows_s'):,} rows/s")
        # Python
        out = run_cmd([sys.executable, str(PY_SCRIPT)], env)
        p = parse_report(out)
        p["implementation"] = "python"
        p["chunk_size"] = cs
        results.append(p)
        print(f"Python chunk={cs:<7} elapsed={p.get('elapsed_s')}s thr={p.get('throughput_rows_s'):,} rows/s")

    out_path = ROOT / "bench-results" / "scenarios.json"
    with open(out_path, "w", encoding="utf-8") as f:
        json.dump(results, f, indent=2)
    print(f"\nWrote {out_path}")


if __name__ == "__main__":
    main()
