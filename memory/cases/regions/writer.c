#include "layout.h"
unsigned touch(struct Item *a, struct Item *b, unsigned x) {
    a->next = b;
    b->parent = a;
    a->value = x;
    return b->value;
}
unsigned update(unsigned *dst, unsigned *src, unsigned value) {
    *dst = value;
    return *src;
}
