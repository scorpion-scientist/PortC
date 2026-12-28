typedef struct Node {
    struct Node *next;
    unsigned value;
} Node;
typedef struct { Node *head, *tail; } Queue;
Node *make(unsigned value);
void append(Queue *, Node *);
Node *remove_first(Queue *);
void drain(Queue *);
