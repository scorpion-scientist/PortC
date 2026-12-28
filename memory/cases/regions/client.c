#include "layout.h"
unsigned relink(struct Item *root, struct Item *node, unsigned tag) {
    return touch(root->parent, node, tag);
}
unsigned observe(struct Item *a, struct Item *b, unsigned v) {
    a->next->value = v;
    return b->parent->value;
}
unsigned pass(unsigned *left, unsigned *right, unsigned x) {
    return update(left, right, x);
}
unsigned windows(unsigned *p, unsigned *q, unsigned x) {
    p[1] = x;
    q[1] = p[0];
    return q[0];
}
unsigned ring(struct Item *x, struct Item *y) {
    x->next = y;
    y->next = x;
    return x->next->next->value;
}
unsigned identify(struct Item *a, struct Item *b) {
    return a->next == b;
}
