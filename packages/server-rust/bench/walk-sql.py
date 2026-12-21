"""SQL-only cold catalogue walk diagnostic on a read-only synthetic seed. Linux, sudo.

    python3 -I walk-sql.py SEED VARIANT [VARIANT ...]

Variants read the same 500-entry catalogue pages as /api/library/changes:
  id     episode WHERE id IN (...), as both servers do
  rowid  resolve rowids through the id index, then read rows in rowid order
  parN   as id, after N read-only connections concurrently prefetch the page's rows
Each variant starts with a dropped page cache. Prints JSON with time, rows and an
ordered ID digest in the id variant's output order."""
import hashlib, json, sqlite3, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor

COLS = ("id, subscription_id, guid, title, description, published, duration, audio_url,"
        " artwork_url, website_url, chapters, audio_updated_at")


def prefetchers(seed, n):
    conns = []
    for _ in range(n):
        c = sqlite3.connect(f"file:{seed}?mode=ro", uri=True, check_same_thread=False)
        c.execute("PRAGMA cache_size=-2048")
        c.execute("PRAGMA mmap_size=0")
        conns.append(c)
    return conns


def walk(db, variant, pool=None, conns=()):
    digest, rows, since = hashlib.sha256(), 0, 0
    while True:
        page = db.execute(
            "SELECT seq,kind,row_id FROM catalogue_change WHERE seq>? ORDER BY seq LIMIT 501",
            (since,)).fetchall()
        more = len(page) > 500
        page = page[:500]
        if not page:
            break
        since = page[-1][0]
        ids = [r[2] for r in page if r[1] == "episode"]
        marks = ",".join("?" * len(ids))
        if conns:
            chunks = [ids[i::len(conns)] for i in range(len(conns))]
            def touch(args):
                c, chunk = args
                c.execute(f"SELECT {COLS} FROM episode WHERE id IN ({','.join('?' * len(chunk))})",
                          chunk).fetchall()
            list(pool.map(touch, zip(conns, chunks)))
        if variant == "id" or conns:
            out = db.execute(f"SELECT {COLS} FROM episode WHERE id IN ({marks})", ids).fetchall()
        else:
            keys = db.execute(f"SELECT rowid, id FROM episode WHERE id IN ({marks})", ids).fetchall()
            order = [k[1] for k in keys]
            rowids = sorted(k[0] for k in keys)
            got = {r[0]: r for r in db.execute(
                f"SELECT {COLS} FROM episode WHERE rowid IN ({','.join('?' * len(rowids))})", rowids)}
            out = [got[i] for i in order]
        for r in out:
            digest.update((r[0] + "\n").encode())
        rows += len(out)
        if not more:
            break
    return rows, digest.hexdigest()


seed = sys.argv[1]
for variant in sys.argv[2:]:
    subprocess.run(["sync"], check=True)
    subprocess.run(["sudo", "-n", "sh", "-c", "echo 3 > /proc/sys/vm/drop_caches"], check=True)
    db = sqlite3.connect(f"file:{seed}?mode=ro", uri=True)
    db.execute("PRAGMA cache_size=-65536")
    db.execute("PRAGMA mmap_size=268435456")
    n = int(variant[3:]) if variant.startswith("par") else 0
    conns = prefetchers(seed, n)
    pool = ThreadPoolExecutor(n) if n else None
    start = time.perf_counter()
    rows, digest = walk(db, variant, pool, conns)
    print(json.dumps({"variant": variant, "seconds": round(time.perf_counter() - start, 2),
                      "rows": rows, "digest": digest, "sqlite": sqlite3.sqlite_version}), flush=True)
    db.close()
