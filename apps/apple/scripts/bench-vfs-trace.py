#!/usr/bin/env python3
"""Explain sync-bench stalls from a PODLIST_SYNC_BENCH_VFS_TRACE file.

usage: bench-vfs-trace.py <trace.tsv> [stall-ms]

Lists each position sample and catalogue page that took at least stall-ms
(default 200) with the file operations that overlapped it, then the slow
writes and WAL truncates of the run. Times are seconds since the first
traced file operation.
"""
import sys

KINDS = ["db", "wal", "other"]


def load(path):
    operations = []
    with open(path) as lines:
        next(lines)
        for line in lines:
            start, duration, thread, name, file, kind, read_only, flags, offset, amount = line.rstrip("\n").split("\t")
            operations.append(dict(start=int(start), duration=int(duration), thread=int(thread), name=name,
                                   file=int(file), kind=int(kind), read_only=int(read_only), flags=int(flags),
                                   offset=int(offset), amount=int(amount)))
    samples, pages = [], []
    with open(path + ".swift.tsv") as lines:
        for line in lines:
            fields = line.rstrip("\n").split("\t")
            if fields[0] == "position":
                samples.append((int(fields[1]), int(fields[2])))
            elif fields[0] == "page":
                end = int(fields[1]) - int(float(fields[5]) * 1e9)  # end of the upsert, before the callback
                pages.append(dict(since=int(fields[2]), start=end - int(float(fields[3]) * 1e9), end=end,
                                  hold=float(fields[4]), paced=fields[6] == "true", phases=fields[7]))
    return operations, samples, pages


def describe(operation, origin):
    role = "reader" if operation["read_only"] == 1 else "rw"
    detail = (f"from {operation['amount'] / 1e9:.2f} GB to {operation['offset'] / 1e6:.1f} MB"
              if operation["name"] == "truncate" else f"offset {operation['offset'] / 1e9:.3f} GB")
    return (f"{operation['name']:<8} {KINDS[operation['kind']]:<5} file {operation['file']:>3} ({role}, thread "
            f"{operation['thread']}) at {(operation['start'] - origin) / 1e9:8.3f}s for "
            f"{operation['duration'] / 1e6:7.1f} ms, {detail}")


def main():
    path = sys.argv[1]
    threshold = float(sys.argv[2]) / 1000 if len(sys.argv) > 2 else 0.2
    operations, samples, pages = load(path)
    origin = min(operation["start"] for operation in operations)

    def overlapping(start, end):
        return [operation for operation in operations
                if operation["name"] not in ("open", "close") and operation["start"] < end
                and operation["start"] + operation["duration"] > start
                and (operation["duration"] >= 5e6 or operation["name"] in ("sync", "truncate"))]

    stalls = [(end - start, f"position sample", start, end) for start, end in samples if end - start >= threshold * 1e9]
    stalls += [(page["hold"] * 1e9, f"page since={page['since']} hold {page['hold'] * 1000:.0f} ms"
                f"{' (paced)' if page['paced'] else ''} {page['phases']}", page["start"], page["end"])
               for page in pages if page["hold"] >= threshold]
    for duration, label, start, end in sorted(stalls, key=lambda stall: stall[2]):
        print(f"\n{label}: {(start - origin) / 1e9:.3f}s, {duration / 1e6:.1f} ms")
        for operation in sorted(overlapping(start, end), key=lambda operation: operation["start"]):
            print("   " + describe(operation, origin))

    print("\nwrites of 40 ms or more:")
    for operation in operations:
        if operation["name"] == "write" and operation["duration"] >= 40e6:
            print("   " + describe(operation, origin))
    print("\nWAL truncates:")
    for operation in operations:
        if operation["name"] == "truncate" and operation["kind"] == 1:
            print("   " + describe(operation, origin))


if __name__ == "__main__":
    main()
