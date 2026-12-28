// Single-threaded probe target. The trace header counts dropped records
// explicitly.
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#define LIMIT 262144u
static uint64_t rows[LIMIT][5], used, missed;
void portc_record(uint64_t site, uint64_t a, uint64_t b, uint64_t n,
                  uint64_t extra) {
  if (used >= LIMIT) {
    ++missed;
    return;
  }
  uint64_t *r = rows[used++];
  r[0] = site;
  r[1] = a;
  r[2] = b;
  r[3] = n;
  r[4] = extra;
}
__attribute__((destructor)) static void finish(void) {
  const char *path = getenv("PORTC_STREAM");
  if (!path)
    return;
  FILE *out = fopen(path, "wb");
  if (!out)
    abort();
  const uint64_t header[2] = {used, missed};
  if (fwrite(header, sizeof(header), 1, out) != 1 ||
      fwrite(rows, sizeof(*rows), used, out) != used || fclose(out))
    abort();
}
