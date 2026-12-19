#include <mach/mach_time.h>
// The same external sampler accounts for the GUI and all living helper PIDs.
#include <libproc.h>
#include <sys/resource.h>
#include <stdio.h>
#include <stdlib.h>
int main(int argc, char **argv) {
    unsigned long long footprint=0, rss=0, cpu=0;
    for(int i=1; i<argc; i++) {
        struct rusage_info_v2 info;
        if(proc_pid_rusage(atoi(argv[i]), RUSAGE_INFO_V2, (rusage_info_t *)&info)) {
            perror("proc_pid_rusage");
            return 1;
        }
        footprint+=info.ri_phys_footprint;
        rss+=info.ri_resident_size;
        cpu+=info.ri_user_time+info.ri_system_time;
    }
    mach_timebase_info_data_t timebase;
    mach_timebase_info(&timebase);
    printf("{\"footprint\":%.3f,\"rss\":%.3f,\"cpu\":%.3f,\"processes\":%d}\n",
        footprint/1048576.,rss/1048576.,(double) cpu*timebase.numer/timebase.denom/1000000.,argc-1);
}
