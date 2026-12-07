#include "SyncBenchmarkSupport.h"
#include <sqlite3.h>

// Apple's SQLite defaults to disabled accounting. Swift cannot call the
// variadic configuration API. Call this before the first connection opens.
int enableSQLiteMemoryAccounting(void) {
    return sqlite3_config(SQLITE_CONFIG_MEMSTATUS, 1);
}
