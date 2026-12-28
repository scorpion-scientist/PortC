static unsigned twice(unsigned x) {
    return x + x;
}
unsigned adjust(unsigned x) {
    unsigned changed = twice(x);
    return changed > 12u ? 12u : changed;
}
