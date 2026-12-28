struct Item {
    unsigned value;
    struct Item *next, *parent;
};
unsigned touch(struct Item *, struct Item *, unsigned);
unsigned update(unsigned *, unsigned *, unsigned);
