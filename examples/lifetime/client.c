#include <stdio.h>
#include <stdlib.h>
unsigned char *expand(unsigned char *, int);
static unsigned char *remembered;
static void remember(unsigned char *p) { remembered = p; }
int main(void) {
    int fail = 0;
    if (scanf("%d", &fail) != 1) return 2;
    unsigned char *base = malloc(2);
    if (!base) return 3;
    base[0] = 23;
    base[1] = 97;
    remember(base + 1);
    unsigned char *next = expand(base, fail);
    if (next) {
        remembered = NULL;
        base = next;
        printf("grown %u\n", (unsigned)base[1]);
    } else {
        printf("denied %d %u\n", remembered == base + 1, (unsigned)*remembered);
        remembered = NULL;
    }
    free(base);
    return 0;
}
