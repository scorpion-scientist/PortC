#include "common.h"

unsigned adjusted(unsigned raw, unsigned maximum) {
    unsigned x = scale(raw);
    if (x > maximum) return maximum;
    return x;
}
unsigned clamp_reading(Reading *sample) {
    if (sample->value > sample->limit)
        sample->value = sample->limit;
    return sample->value;
}
int flagged(const Reading *p) {
    return p && p->value > 5u && p->value < p->limit;
}
void place(unsigned *p, unsigned v) {
    *p = scale(v);
}
void snapshot(unsigned n, const unsigned *from, unsigned *to) {
    for (unsigned k = 0; k < n; ++k) to[k] = from[k];
}
double rounded(double x) { return (double)(float)x; }
unsigned invoke(unsigned (*hook)(unsigned), unsigned x) {
    return hook(x);
}
