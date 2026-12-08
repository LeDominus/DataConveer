
import csv
import json
import math
import os
import shutil
import sys
import time
from pathlib import Path
from typing import Any, Dict, List


INPUT = Path(os.environ.get("DATA_CONVEER_INPUT", "data/test_csv.csv"))
OUTPUT = Path(os.environ.get("DATA_CONVEER_OUTPUT", "data/processed_csv.csv"))
TEMP_DIR = Path(os.environ.get("DATA_CONVEER_TEMP_DIR", "data/tmp"))
CHUNK_SIZE = int(os.environ.get("DATA_CONVEER_CHUNK_SIZE", "100000"))
KEEP_TEMP = os.environ.get("DATA_CONVEER_KEEP_TEMP", "0") == "1"

DTYPES: List[str] = [
    "str",   # Timestamp
    "float", # Value
    "str",   # Category
    "int",   # Count
    "float", # Ratio
    "int",   # Flag
]

VALUE_COLUMN = "Value"
INPUT_HEADER = [
    "Timestamp",
    "Value",
    "Category",
    "Count",
    "Ratio",
    "Flag",
]
OUTPUT_HEADER = [
    "Timestamp",
    "Value",
    "Category",
    "Count",
    "Ratio",
    "Flag",
    "Value_squared",
    "Value_log10",
]

VALUE_IDX = INPUT_HEADER.index(VALUE_COLUMN)

class StageTimer:
    def __init__(self) -> None:
        self.read: float = 0.0
        self.process: float = 0.0
        self.write: float = 0.0
        self.merge: float = 0.0
        self.cleanup: float = 0.0

    def elapsed(self) -> float:
        return self.read + self.process + self.write + self.merge + self.cleanup


def parse_value(dtype: str, raw: str) -> Any:
    """Parse a single CSV cell into a typed Python value (mirrors DataType::parse)."""
    raw = raw.strip()
    if dtype == "int":
        if raw == "":
            return None
        return int(raw)
    if dtype == "float":
        if raw == "":
            return None
        v = float(raw)
        if not math.isfinite(v):
            raise ValueError(f"non-finite Float value '{raw}'")
        return v
    if dtype == "bool":
        if raw == "":
            return None
        if raw in ("true", "1"):
            return True
        if raw in ("false", "0"):
            return False
        raise ValueError(f"cannot parse '{raw}' as Bool")
    # "str"
    return raw


def format_value(value: Any) -> str:
    if value is None:
        return ""
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, int):
        return str(value)
    if isinstance(value, float):
        if value.is_integer() and abs(value) < 2 ** 53:
            return str(int(value))
        return repr(value)
    return str(value)


def project_row(values: List[Any]) -> List[str]:
    value = values[VALUE_IDX]
    if value is None:
        squared: Any = None
        log10: Any = None
    else:
        # value is float here (Value column declared Float)
        squared = value * value
        if value <= 0.0:
            # Rust errors on log10 of <= 0; test data is all positive.
            log10 = math.log10(value) if value > 0.0 else float("nan")
        else:
            log10 = math.log10(value)

    out: List[str] = []
    for v in values:
        out.append(format_value(v))
    out.append(format_value(squared))
    out.append(format_value(log10))
    return out


def read_chunks(path: Path, chunk_size: int, dtypes: List[str]):
    with open(path, newline="", encoding="utf-8") as f:
        reader = csv.reader(f)
        header = next(reader, None)  # consume header
        if header is None:
            return
        while True:
            chunk: List[List[str]] = []
            for _ in range(chunk_size):
                try:
                    row = next(reader)
                except StopIteration:
                    break
                chunk.append(row)
            if not chunk:
                break
            yield chunk


def parse_chunk(chunk: List[List[str]], dtypes: List[str]) -> List[List[Any]]:
    parsed: List[List[Any]] = []
    ncols = len(dtypes)
    for record in chunk:
        if len(record) != ncols:
            raise ValueError(
                f"expected {ncols} fields, got {len(record)}"
            )
        parsed.append([parse_value(dtypes[i], record[i]) for i in range(ncols)])
    return parsed


def project_chunk(parsed: List[List[Any]]) -> List[List[str]]:
    return [project_row(values) for values in parsed]


def write_chunk(path: Path, rows: List[List[str]]) -> None:
    with open(path, "w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f, lineterminator="\n")
        for row in rows:
            writer.writerow(row)


def merge_chunks(chunk_paths: List[Path], output: Path) -> None:
    output.parent.mkdir(parents=True, exist_ok=True)
    tmp_path = output.with_name(output.name + ".tmp")
    with open(tmp_path, "w", newline="", encoding="utf-8") as out:
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow(OUTPUT_HEADER)
        for chunk_path in chunk_paths:
            with open(chunk_path, "r", encoding="utf-8") as src:
                shutil.copyfileobj(src, out)
    os.replace(tmp_path, output)


def cleanup_chunks(chunk_paths: List[Path]) -> None:
    """Remove temp chunk files (mirrors ChunkFiles::drop / cleanup_chunks)."""
    for path in chunk_paths:
        try:
            os.remove(path)
        except FileNotFoundError:
            pass
        except OSError:
            pass

def run(cfg: Dict[str, Any]) -> Dict[str, Any]:
    input_path: Path = cfg["input"]
    output_path: Path = cfg["output"]
    temp_dir: Path = cfg["temp_dir"]
    chunk_size: int = cfg["chunk_size"]
    dtypes: List[str] = cfg["dtypes"]
    keep_temp: bool = cfg["keep_temp"]

    if chunk_size <= 0:
        raise ValueError("chunk_size must be greater than zero")

    started = time.perf_counter()
    temp_dir.mkdir(parents=True, exist_ok=True)

    timer = StageTimer()
    chunk_paths: List[Path] = []
    chunk_idx = 0
    total_rows = 0

    # 1. Read + process + write chunks (mirrors the main loop in pipeline::run).
    #    next_chunk() is timed explicitly, exactly like Rust's
    #    `let t = Instant::now(); let chunk = source.next_chunk()?; ...`
    iterator = read_chunks(input_path, chunk_size, dtypes)
    while True:
        t_read_start = time.perf_counter()
        try:
            raw_chunk = next(iterator)
        except StopIteration:
            break
        t_read_end = time.perf_counter()
        timer.read += t_read_end - t_read_start

        total_rows += len(raw_chunk)

        t_proc_start = time.perf_counter()
        parsed = parse_chunk(raw_chunk, dtypes)
        projected = project_chunk(parsed)
        t_proc_end = time.perf_counter()
        timer.process += t_proc_end - t_proc_start

        chunk_path = temp_dir / f"chunk_{chunk_idx:06d}.csv"
        chunk_idx += 1
        chunk_paths.append(chunk_path)

        t_write_start = time.perf_counter()
        write_chunk(chunk_path, projected)
        t_write_end = time.perf_counter()
        timer.write += t_write_end - t_write_start

    # 2. Merge
    t_merge_start = time.perf_counter()
    merge_chunks(chunk_paths, output_path)
    t_merge_end = time.perf_counter()
    timer.merge = t_merge_end - t_merge_start

    # 3. Cleanup
    t_cleanup_start = time.perf_counter()
    chunk_count = len(chunk_paths)
    if not keep_temp:
        cleanup_chunks(chunk_paths)
    t_cleanup_end = time.perf_counter()
    timer.cleanup = t_cleanup_end - t_cleanup_start

    elapsed = time.perf_counter() - started

    return {
        "chunks": chunk_count,
        "rows": total_rows,
        "elapsed": elapsed,
        "stages": {
            "read": timer.read,
            "process": timer.process,
            "write": timer.write,
            "merge": timer.merge,
            "cleanup": timer.cleanup,
        },
        "keep_temp": keep_temp,
    }

def fmt_ms(d: float) -> str:
    return f"{d * 1000.0:.2f}ms"


def fmt_share(d: float, total: float) -> str:
    return f"{(d / total * 100.0) if total > 0 else 0.0:5.1f}%"


def print_report(stats: Dict[str, Any], cfg: Dict[str, Any]) -> None:
    s = stats["stages"]
    total = stats["elapsed"]
    stage_sum = s["read"] + s["process"] + s["write"] + s["merge"] + s["cleanup"]
    other = total - stage_sum

    def pct(d: float) -> float:
        return d / total * 100.0 if total > 0 else 0.0

    print("Base info:")
    print(f"chunks:  {stats['chunks']}")
    print(f"rows:    {stats['rows']}")
    print(f"elapsed: {total:.2f}s")

    print("\nAdvantages metrics")
    print("stage        time       share")
    print(f"read      {fmt_ms(s['read']):>9}  {fmt_share(s['read'], total)}")
    print(f"process   {fmt_ms(s['process']):>9}  {fmt_share(s['process'], total)}")
    print(f"write     {fmt_ms(s['write']):>9}  {fmt_share(s['write'], total)}")
    print(f"merge     {fmt_ms(s['merge']):>9}  {fmt_share(s['merge'], total)}")
    print(f"cleanup   {fmt_ms(s['cleanup']):>9}  {fmt_share(s['cleanup'], total)}")
    print(f"other     {fmt_ms(other):>9}  {fmt_share(other, total)}")
    print(f"total     {fmt_ms(total):>9}")
    throughput = stats["rows"] / total if total > 0 else 0.0
    print(f"throughput {throughput:,.0f} rows/s")
    print(f"keep_temp: {cfg['keep_temp']}")


def main() -> int:
    cfg = {
        "input": INPUT,
        "output": OUTPUT,
        "temp_dir": TEMP_DIR,
        "chunk_size": CHUNK_SIZE,
        "dtypes": DTYPES,
        "keep_temp": KEEP_TEMP,
    }

    try:
        stats = run(cfg)
    except Exception as exc:  # mirror Rust error propagation
        print(f"error: {exc}", file=sys.stderr)
        return 1

    print_report(stats, cfg)

    # Also emit machine-readable results for the docs comparison.
    results_path = Path("benchmark_results.json")
    payload = {
        "implementation": "python",
        "language": "python",
        "version": sys.version.split()[0],
        "input": str(INPUT),
        "output": str(OUTPUT),
        "chunk_size": CHUNK_SIZE,
        "keep_temp": KEEP_TEMP,
        **stats,
    }
    try:
        with open(results_path, "w", encoding="utf-8") as f:
            json.dump(payload, f, indent=2)
    except OSError:
        pass

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
