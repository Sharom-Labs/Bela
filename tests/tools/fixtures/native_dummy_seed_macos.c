#include <time.h>
#include <sys/time.h>
#include <dlfcn.h>
#include <string.h>
/* Census-only seed input. Python deadlines and all monotonic clocks stay real. */
static int native_caller(void *address) {
    Dl_info info;
    return dladdr(address, &info) && info.dli_fname
        && strstr(info.dli_fname, "_sympy_bela") != NULL;
}
static int frozen_clock(clockid_t clock, struct timespec *out) {
    if (clock != CLOCK_REALTIME || !native_caller(__builtin_return_address(0)))
        return clock_gettime(clock, out);
    out->tv_sec = 1700000000;
    out->tv_nsec = 123456789;
    return 0;
}
static int frozen_timeval(struct timeval *out, void *zone) {
    if (!native_caller(__builtin_return_address(0))) return gettimeofday(out, zone);
    out->tv_sec = 1700000000;
    out->tv_usec = 123456;
    return 0;
}
#define INTERPOSE(replacement, original) \
    __attribute__((used)) static const struct { const void *new_fn; const void *old_fn; } \
    hook_##original __attribute__((section("__DATA,__interpose"))) = { \
        (const void *)(unsigned long)&replacement, (const void *)(unsigned long)&original }
INTERPOSE(frozen_clock, clock_gettime);
INTERPOSE(frozen_timeval, gettimeofday);
