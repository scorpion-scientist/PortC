#include <stdlib.h>
static int deny;
void *__real_realloc(void *base, size_t count);
void *__wrap_realloc(void *base, size_t count) {
    return deny ? NULL : __real_realloc(base, count);
}
unsigned char *expand(unsigned char *base, int fail) {
    deny = fail;
    return realloc(base, 8);
}
