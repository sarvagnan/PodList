// Read the benchmark child's macOS process counters. No system-wide sampling.
#include <libproc.h>
#include <mach/mach_time.h>
#include <stdint.h>

int snapshot(int pid, double *cpu_ms, double *joules) {
    struct rusage_info_v6 usage = {0};
    mach_timebase_info_data_t clock;
    if (proc_pid_rusage(pid, RUSAGE_INFO_V6, (rusage_info_t *)&usage) ||
        mach_timebase_info(&clock) != KERN_SUCCESS || !usage.ri_energy_nj)
        return -1;
    *cpu_ms = (double)(usage.ri_user_time + usage.ri_system_time) * clock.numer / clock.denom / 1e6;
    *joules = (double)usage.ri_energy_nj / 1e9;
    return 0;
}
