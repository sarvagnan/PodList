#pragma once

int enableSQLiteMemoryAccounting(void);

// Bench-only file I/O trace. Install before the first connection opens.
int podlistVFSTraceInstall(void);
int podlistVFSTraceWrite(const char *path);
unsigned long long podlistUptimeNanoseconds(void);
