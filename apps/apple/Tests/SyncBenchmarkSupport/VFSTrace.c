#include "SyncBenchmarkSupport.h"
#include <pthread.h>
#include <sqlite3.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

// A pass-through VFS for the sync benchmark. It records every open, sync and
// truncate, and every other file operation that takes at least 2 ms, on the
// same uptime clock the Swift side uses for position samples and pages.

enum { OP_OPEN, OP_CLOSE, OP_READ, OP_WRITE, OP_SYNC, OP_TRUNCATE, OP_FILESIZE, OP_LOCK, OP_UNLOCK, OP_SHMMAP, OP_SHMLOCK, OP_SLEEP };
static const char *operationNames[] = {
    "open", "close", "read", "write", "sync", "truncate", "filesize", "lock", "unlock", "shmmap", "shmlock", "sleep"
};

typedef struct {
    unsigned long long start, duration, thread;
    long long offset, amount;
    int operation, file, kind, readOnly, flags;
} TraceEvent;

typedef struct {
    sqlite3_file base;
    int id, kind, readOnly;
    sqlite3_file *real;
} TraceFile;

enum { CAPACITY = 200000 };
static const unsigned long long slowNanoseconds = 2000000;
static TraceEvent *events;
static atomic_long eventCount;
static atomic_int nextFileID;
static sqlite3_vfs *realVFS;
static sqlite3_vfs traceVFS;

unsigned long long podlistUptimeNanoseconds(void) { return clock_gettime_nsec_np(CLOCK_UPTIME_RAW); }

static void record(int operation, TraceFile *file, unsigned long long start, int flags, long long offset, long long amount, int always) {
    unsigned long long duration = podlistUptimeNanoseconds() - start;
    if (!always && duration < slowNanoseconds) return;
    long index = atomic_fetch_add(&eventCount, 1);
    if (index >= CAPACITY) return;
    unsigned long long thread = 0;
    pthread_threadid_np(NULL, &thread);
    events[index] = (TraceEvent){ start, duration, thread, offset, amount, operation,
                                  file ? file->id : -1, file ? file->kind : -1, file ? file->readOnly : -1, flags };
}

#define REAL(f) (((TraceFile *)(f))->real)
#define TIMED(operation, flags, offset, amount, always, call) \
    unsigned long long start = podlistUptimeNanoseconds(); \
    int rc = call; \
    record(operation, (TraceFile *)f, start, flags, offset, amount, always); \
    return rc;

static int traceClose(sqlite3_file *f) {
    TIMED(OP_CLOSE, 0, 0, 0, 1, REAL(f)->pMethods ? REAL(f)->pMethods->xClose(REAL(f)) : SQLITE_OK)
}
static int traceRead(sqlite3_file *f, void *buffer, int amount, sqlite3_int64 offset) {
    TIMED(OP_READ, 0, offset, amount, 0, REAL(f)->pMethods->xRead(REAL(f), buffer, amount, offset))
}
static int traceWrite(sqlite3_file *f, const void *buffer, int amount, sqlite3_int64 offset) {
    TIMED(OP_WRITE, 0, offset, amount, 0, REAL(f)->pMethods->xWrite(REAL(f), buffer, amount, offset))
}
static int traceTruncate(sqlite3_file *f, sqlite3_int64 size) {
    // amount is the size before truncation.
    sqlite3_int64 before = 0;
    REAL(f)->pMethods->xFileSize(REAL(f), &before);
    TIMED(OP_TRUNCATE, 0, size, before, 1, REAL(f)->pMethods->xTruncate(REAL(f), size))
}
static int traceSync(sqlite3_file *f, int flags) {
    TIMED(OP_SYNC, flags, 0, 0, 1, REAL(f)->pMethods->xSync(REAL(f), flags))
}
static int traceFileSize(sqlite3_file *f, sqlite3_int64 *size) {
    TIMED(OP_FILESIZE, 0, 0, 0, 0, REAL(f)->pMethods->xFileSize(REAL(f), size))
}
static int traceLock(sqlite3_file *f, int level) {
    TIMED(OP_LOCK, level, 0, 0, 0, REAL(f)->pMethods->xLock(REAL(f), level))
}
static int traceUnlock(sqlite3_file *f, int level) {
    TIMED(OP_UNLOCK, level, 0, 0, 0, REAL(f)->pMethods->xUnlock(REAL(f), level))
}
static int traceCheckReservedLock(sqlite3_file *f, int *out) { return REAL(f)->pMethods->xCheckReservedLock(REAL(f), out); }
static int traceFileControl(sqlite3_file *f, int operation, void *argument) { return REAL(f)->pMethods->xFileControl(REAL(f), operation, argument); }
static int traceSectorSize(sqlite3_file *f) { return REAL(f)->pMethods->xSectorSize(REAL(f)); }
static int traceDeviceCharacteristics(sqlite3_file *f) { return REAL(f)->pMethods->xDeviceCharacteristics(REAL(f)); }
static int traceShmMap(sqlite3_file *f, int region, int size, int extend, void volatile **pointer) {
    TIMED(OP_SHMMAP, extend, region, size, 0, REAL(f)->pMethods->xShmMap(REAL(f), region, size, extend, pointer))
}
static int traceShmLock(sqlite3_file *f, int offset, int count, int flags) {
    TIMED(OP_SHMLOCK, flags, offset, count, 0, REAL(f)->pMethods->xShmLock(REAL(f), offset, count, flags))
}
static void traceShmBarrier(sqlite3_file *f) { REAL(f)->pMethods->xShmBarrier(REAL(f)); }
static int traceShmUnmap(sqlite3_file *f, int deleteFlag) { return REAL(f)->pMethods->xShmUnmap(REAL(f), deleteFlag); }
static int traceFetch(sqlite3_file *f, sqlite3_int64 offset, int amount, void **pointer) { return REAL(f)->pMethods->xFetch(REAL(f), offset, amount, pointer); }
static int traceUnfetch(sqlite3_file *f, sqlite3_int64 offset, void *pointer) { return REAL(f)->pMethods->xUnfetch(REAL(f), offset, pointer); }

static const sqlite3_io_methods traceMethods = {
    3, traceClose, traceRead, traceWrite, traceTruncate, traceSync, traceFileSize, traceLock, traceUnlock,
    traceCheckReservedLock, traceFileControl, traceSectorSize, traceDeviceCharacteristics,
    traceShmMap, traceShmLock, traceShmBarrier, traceShmUnmap, traceFetch, traceUnfetch
};

static int traceOpen(sqlite3_vfs *vfs, const char *name, sqlite3_file *f, int flags, int *outFlags) {
    TraceFile *file = (TraceFile *)f;
    file->real = (sqlite3_file *)&file[1];
    file->id = atomic_fetch_add(&nextFileID, 1);
    // 0 = main database, 1 = WAL, 2 = anything else.
    file->kind = (flags & SQLITE_OPEN_MAIN_DB) ? 0 : (flags & SQLITE_OPEN_WAL) ? 1 : 2;
    file->readOnly = (flags & SQLITE_OPEN_READONLY) ? 1 : 0;
    unsigned long long start = podlistUptimeNanoseconds();
    int rc = realVFS->xOpen(realVFS, name, file->real, flags, outFlags);
    file->base.pMethods = file->real->pMethods ? &traceMethods : NULL;
    record(OP_OPEN, file, start, flags, 0, 0, 1);
    return rc;
}
static int traceDelete(sqlite3_vfs *v, const char *name, int sync) { return realVFS->xDelete(realVFS, name, sync); }
static int traceAccess(sqlite3_vfs *v, const char *name, int flags, int *out) { return realVFS->xAccess(realVFS, name, flags, out); }
static int traceFullPathname(sqlite3_vfs *v, const char *name, int count, char *out) { return realVFS->xFullPathname(realVFS, name, count, out); }
static void *traceDlOpen(sqlite3_vfs *v, const char *name) { return realVFS->xDlOpen(realVFS, name); }
static void traceDlError(sqlite3_vfs *v, int count, char *message) { realVFS->xDlError(realVFS, count, message); }
static void (*traceDlSym(sqlite3_vfs *v, void *handle, const char *symbol))(void) { return realVFS->xDlSym(realVFS, handle, symbol); }
static void traceDlClose(sqlite3_vfs *v, void *handle) { realVFS->xDlClose(realVFS, handle); }
static int traceRandomness(sqlite3_vfs *v, int count, char *out) { return realVFS->xRandomness(realVFS, count, out); }
static int traceSleep(sqlite3_vfs *v, int microseconds) {
    unsigned long long start = podlistUptimeNanoseconds();
    int rc = realVFS->xSleep(realVFS, microseconds);
    record(OP_SLEEP, NULL, start, 0, microseconds, 0, 1);
    return rc;
}
static int traceCurrentTime(sqlite3_vfs *v, double *out) { return realVFS->xCurrentTime(realVFS, out); }
static int traceGetLastError(sqlite3_vfs *v, int count, char *out) { return realVFS->xGetLastError(realVFS, count, out); }
static int traceCurrentTimeInt64(sqlite3_vfs *v, sqlite3_int64 *out) { return realVFS->xCurrentTimeInt64(realVFS, out); }

int podlistVFSTraceInstall(void) {
    realVFS = sqlite3_vfs_find(NULL);
    events = calloc(CAPACITY, sizeof(TraceEvent));
    if (!realVFS || !events) return SQLITE_ERROR;
    traceVFS = (sqlite3_vfs){
        2, (int)(sizeof(TraceFile) + realVFS->szOsFile), realVFS->mxPathname, NULL, "podlist-bench-trace", NULL,
        traceOpen, traceDelete, traceAccess, traceFullPathname, traceDlOpen, traceDlError, traceDlSym, traceDlClose,
        traceRandomness, traceSleep, traceCurrentTime, traceGetLastError, traceCurrentTimeInt64
    };
    return sqlite3_vfs_register(&traceVFS, 1);
}

int podlistVFSTraceWrite(const char *path) {
    FILE *out = fopen(path, "w");
    if (!out) return 1;
    long count = atomic_load(&eventCount);
    if (count > CAPACITY) count = CAPACITY;
    fprintf(out, "start\tduration\tthread\toperation\tfile\tkind\treadOnly\tflags\toffset\tamount\n");
    for (long i = 0; i < count; i++) {
        TraceEvent e = events[i];
        fprintf(out, "%llu\t%llu\t%llu\t%s\t%d\t%d\t%d\t%d\t%lld\t%lld\n", e.start, e.duration, e.thread,
                operationNames[e.operation], e.file, e.kind, e.readOnly, e.flags, e.offset, e.amount);
    }
    return fclose(out) != 0;
}
