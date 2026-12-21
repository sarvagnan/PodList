"""Prepare a closed, disposable Electron profile for a scroll-only test.

Pass the database path of the local synthetic RSS fixture. Retain the client's
migrations, View definitions, user state and VFS headers. Only the catalogue
is populated in bulk. Never point this at a user's profile.
"""
from pathlib import Path
import shutil
import sqlite3
import sys
import tempfile
import os

root = Path(os.environ.get("PODLIST_BENCH_OUT") or Path(__file__).resolve().parents[1] / "target/full")
source = Path(sys.argv[1]).resolve(strict=True)
assert source.name == "podlist.db" and source.parent.name.startswith("podlist-demo-")
template = root / "electron-template"
target = root / "electron-seed"
assert not target.exists()
# The pinned AccessHandlePoolVFS reserves the first 4096 bytes of each
# file for the logical name, checksum and padding. Only touch test copies.
with tempfile.TemporaryDirectory(dir=root) as work:
    db = Path(work) / "podlist.db"
    paths = {}
    for path in template.glob("Partitions/*/File System/*/t/[0-9][0-9]/[0-9]*"):
        with path.open("rb") as handle:
            name = handle.read(512).split(b"\0")[0].decode()
            if name in ("/podlist.db", "/podlist.db-wal"):
                paths[name] = path.relative_to(template)
                handle.seek(4096)
                with (Path(work) / name[1:]).open("xb") as out:
                    shutil.copyfileobj(handle, out, 1 << 20)
    assert "/podlist.db" in paths
    conn = sqlite3.connect(db, uri=True)
    conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    conn.execute("PRAGMA journal_mode=DELETE")
    conn.execute("ATTACH DATABASE ? AS fixture", (source.as_uri() + "?mode=ro",))
    def one(sql):
        return conn.execute(sql).fetchone()[0]
    assert one("SELECT count(*) FROM main.view WHERE id='bench-catalogue'") == 1
    assert one("SELECT count(*) FROM fixture.episode") == 1000000
    assert one("SELECT count(*) FROM fixture.subscription WHERE title LIKE 'Synthetic Podcast %'") == 2858
    assert one("SELECT count(*) FROM main.episode") > 0
    with conn:
        conn.execute("DELETE FROM main.episode")
        for table in ("subscription", "episode"):
            fields = ",".join(row[1] for row in conn.execute(f"PRAGMA main.table_info({table})"))
            conn.execute(f"INSERT OR REPLACE INTO main.{table} ({fields}) SELECT {fields} FROM fixture.{table}")
        conn.execute("UPDATE main.sync_meta SET value=CAST((SELECT max(seq) FROM fixture.catalogue_change) AS TEXT) WHERE key='catalogueCursor'")
    assert one("SELECT count(*) FROM main.episode") == 1000000
    assert one("SELECT count(*) FROM main.subscription") == 2858
    conn.execute("PRAGMA journal_mode=WAL")
    conn.close()
    shutil.copytree(template, target, symlinks=True)
    for name, relative in paths.items():
        file = target / relative
        assert not file.is_symlink() and file.resolve().is_relative_to(target)
        with file.open("r+b") as handle:
            handle.truncate(4096)
            if name == "/podlist.db":
                handle.seek(4096)
                with db.open("rb") as data:
                    shutil.copyfileobj(data, handle, 1 << 20)
