#!/bin/sh
# Serial measured series. Usage: sh bench/series.sh <count> <origin> <results.jsonl> <client[:seed]>...
# A client's seed is a database path, or "electron" for the staged Electron seed.
set -u
count="$1"; origin="$2"; out="$3"; shift 3
for spec in "$@"; do
    name="${spec%%:*}"; seed=""
    [ "$name" != "$spec" ] && seed="${spec#*:}"
    PODLIST_SCALE_SEED="$seed" PODLIST_TRIALS="$out" node bench/run.mjs scale "$count" "$origin" "$name" 2>&1 | grep -v '^    at ' | cut -c1-600
    sleep 20
done
echo SERIES DONE
