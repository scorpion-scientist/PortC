#include "common.h"

unsigned scale(unsigned value) {
    return value * FACTOR;
}
static unsigned char narrow(unsigned v) {
    return (unsigned char)(v + 1u);
}
unsigned masked(unsigned v) {
    return narrow(v) & 31u;
}
