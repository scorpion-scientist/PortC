#include <stdio.h>
unsigned adjust(unsigned);
int main(void) {
    unsigned value = adjust(9u);
    if (value > 8u) puts("above limit");
    else puts("in range");
    puts("complete");
    return (int)value;
}
