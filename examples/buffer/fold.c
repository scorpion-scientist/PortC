#include <stdlib.h>

unsigned digest(unsigned n, unsigned seed) {
    unsigned *data = malloc(n * sizeof *data);
    if (!data) return 0u;
    for (unsigned i = 0; i < n; i++) data[i] = seed + i;
    unsigned sum = 0;
    for (unsigned j = 0; j < n; j++) sum += data[j];
    free(data);
    return sum;
}
