#include "queue.h"
#include <stdio.h>
#include <stdlib.h>
unsigned next_value(unsigned x) { return (x + 1u) * 11u; }
int main(void) {
    Queue q = {0};
    for (unsigned i = 0; i < 3; i++) {
        Node *n = make(next_value(i));
        if (!n) {
            drain(&q);
            printf("denied %u\n", i);
            return 2;
        }
        append(&q, n);
    }
    Node *first = remove_first(&q);
    append(&q, first);
    printf("front %u, same tail %d\n", q.head->value, q.tail == first);
    drain(&q);
    return 0;
}
