// Optional GNU ld fault model. Only direct references in linked objects
// participate. A full process allocator interposer would change the observer.
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>

void *__real_malloc(size_t);
void *__real_calloc(size_t, size_t);
void *__real_realloc(void *, size_t);
static unsigned long ordinal;
static unsigned long requested;
static int hit;

__attribute__((constructor)) static void setup_failure(void) {
    const char *s = getenv("PORTC_FAIL_AT");
    if (s) requested = strtoul(s, NULL, 10);
}

static int deny(void) {
    ++ordinal;
    if (!requested || requested != ordinal) return 0;
    hit = 1;
    errno = ENOMEM;
    return 1;
}
void *__wrap_malloc(size_t n) {
    return deny() ? NULL : __real_malloc(n);
}
void *__wrap_calloc(size_t n, size_t width) {
    return deny() ? NULL : __real_calloc(n, width);
}
void *__wrap_realloc(void *p, size_t n) {
    return deny() ? NULL : __real_realloc(p, n);
}
__attribute__((destructor)) static void report_failure(void) {
    const char *dest = getenv("PORTC_FAIL_RESULT");
    if (!dest) return;
    FILE *out = fopen(dest, "wb");
    if (!out || fprintf(out, "%d %lu\n", hit, ordinal) < 0 || fclose(out)) abort();
}
