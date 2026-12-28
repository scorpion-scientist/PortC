#include <stdlib.h>
#include <stdio.h>
typedef struct Point { struct Point *left, *right; unsigned payload; } Point;
static int explore(unsigned value, unsigned fail, unsigned *seen, int *same, int *cycle) {
    Point *p[4] = {0};
    int code = -1;
    for (unsigned i = 0; i < 4; i++) {
        if (fail == i + 1 || !(p[i] = calloc(1, sizeof(Point)))) goto done;
    }
    p[0]->left = p[1];
    p[0]->right = p[2];
    p[1]->left = p[3];
    p[2]->right = p[3];
    p[3]->left = p[0];
    Point *a = p[0]->left->left;
    Point *b = p[0]->right->right;
    a->payload = value;
    *seen = b->payload;
    *same = a == b;
    *cycle = b->left == p[0];
    code = 0;
done:
    for (unsigned i = 0; i < 4; i++) free(p[i]);
    return code;
}
int main(void) {
    unsigned values[3] = {0,100,~0u};
    for (unsigned i = 0; i < 3; ++i) {
        for (unsigned fail = 0; fail <= 4; ++fail) {
            unsigned seen = 17;
            int same = 8, cycle = 9;
            int rc = explore(values[i], fail, &seen, &same, &cycle);
            printf("%u,%u,%d,%u,%d,%d\n", values[i], fail, rc, seen, same, cycle);
        }
    }
    return 0;
}
