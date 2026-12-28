#include "queue.h"
#include <stdlib.h>

Node *make(unsigned value) {
    Node *entry = malloc(sizeof *entry);
    if (entry) {
        entry->next = NULL;
        entry->value = value;
    }
    return entry;
}

void append(Queue *q, Node *n) {
    if (q->tail) q->tail->next = n;
    else q->head = n;
    q->tail = n;
}

Node *remove_first(Queue *q) {
    Node *n = q->head;
    if (n) {
        q->head = n->next;
        if (!q->head) q->tail = NULL;
        n->next = NULL;
    }
    return n;
}

void drain(Queue *q) {
    while (q->head) free(remove_first(q));
}
