#include <stdlib.h>
unsigned *acquire(unsigned *loan, unsigned own) {
    return own ? calloc(1,sizeof(unsigned)) : loan;
}
void finish(unsigned *item, unsigned own) {
    if (own) free(item);
}
