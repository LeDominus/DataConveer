import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RUST_BIN = ROOT / "target" / "release" / "data_conveer.exe"
PY_SCRIPT = ROOT / "benchmark_python_script.py"

N_RUNS = 5


def parse_report(text: str) -> dict:
    """Parse the Rust/Python 'Advantages metrics' report into a dict."""
    data = {}
    m = re.search(r"rows:\s+(\d+)", text)
    if m:
        data["rows"] = int(m.group(1))
    m = re.search(r"chunks:\s+(\d+)", text)
    if m:
        data["chunks"] = int(m.group(1))
    m = re.search(r"elapsed:\s*([\d.]+)s", text)
    if m:
        data["elapsed_s"] = float(m.group(1))
    m = re.search(r"throughput\s+([\d,]+)\s+rows/s", text)
    if m:
        data["throughput_rows_s"] = int(m.group(1).replace(",", ""))
    # stage times: capture "read      432.85ms  33.6%" etc.
    for stage in ("read", "process", "write", "merge", "cleanup", "other", "total"):
        m = re.search(
            rf"{stage}\s+([\d.]+)ms\s+([\d.]+)%", text
        )
        if m:
            data[f"{stage}_ms"] = float(m.group(1))
            data[f"{stage}_pct"] = float(m.group(2))
    return data


def run_cmd(cmd):
    res = subprocess.run(
        cmd, capture_output=True, text=True, cwd=ROOT
    )
    if res.returncode != 0:
        print("STDERR:", res.stderr, file=sys.stderr)
    return res.stdout


def main():
    results = {"rust": [], "python": []}

    for i in range(N_RUNS):
        out = run_cmd([str(RUST_BIN)])
        r = parse_report(out)
        r["run"] = i + 1
        results["rust"].append(r)
        print(f"Rust run {i+1}: elapsed={r.get('elapsed_s')}s throughput={r.get('throughput_rows_s')} rows/s")

    for i in range(N_RUNS):
        out = run_cmd([sys.executable, str(PY_SCRIPT)])
        p = parse_report(out)
        p["run"] = i + 1
        results["python"].append(p)
        print(f"Python run {i+1}: elapsed={p.get('elapsed_s')}s throughput={p.get('throughput_rows_s')} rows/s")

    def avg(key, impl):
        vals = [x[key] for x in results[impl] if key in x]
        return sum(vals) / len(vals) if vals else None

    summary = {}
    for impl in ("rust", "python"):
        summary[impl] = {
            "runs": results[impl],
            "avg_elapsed_s": avg("elapsed_s", impl),
            "avg_throughput": avg("throughput_rows_s", impl),
            "avg_read_ms": avg("read_ms", impl),
            "avg_process_ms": avg("process_ms", impl),
            "avg_write_ms": avg("write_ms", impl),
            "avg_merge_ms": avg("merge_ms", impl),
            "avg_cleanup_ms": avg("cleanup_ms", impl),
            "avg_other_ms": avg("other_ms", impl),
        }

    rust_avg = summary["rust"]["avg_elapsed_s"]
    py_avg = summary["python"]["avg_elapsed_s"]
    summary["comparison"] = {
        "rust_avg_elapsed_s": rust_avg,
        "python_avg_elapsed_s": py_avg,
        "speedup": (py_avg / rust_avg) if rust_avg else None,
        "rust_avg_throughput": summary["rust"]["avg_throughput"],
        "python_avg_throughput": summary["python"]["avg_throughput"],
    }

    out_path = ROOT / "bench-results" / "results.json"
    with open(out_path, "w", encoding="utf-8") as f:
        json.dump(summary, f, indent=2)
    print(f"\nWrote {out_path}")
    print(f"\n=== SUMMARY ===")
    print(f"Rust  avg elapsed: {rust_avg:.3f}s  throughput: {summary['rust']['avg_throughput']:,.0f} rows/s")
    print(f"Python avg elapsed: {py_avg:.3f}s  throughput: {summary['python']['avg_throughput']:,.0f} rows/s")
    print(f"Python is {summary['comparison']['speedup']:.2f}x slower than Rust")


if __name__ == "__main__":
    main()
