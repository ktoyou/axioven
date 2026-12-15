/* Build this client with the header and library from a withdraw export. */
#include "axioven.h"
#include <inttypes.h>
#include <stdio.h>

int main(void) {
    AxiovenResult first = axioven_v1_call(100, 20);
    if (first.status != AXIOVEN_OK || first.value != 80) return 1;
    printf("%" PRId64 "\n", first.value);

    AxiovenResult rejected = axioven_v1_call(100, 200);
    if (rejected.status != AXIOVEN_PRECONDITION || rejected.value != 0) return 2;
    printf("%s:%" PRIu32 ":%" PRIu32 " R%" PRIu32 "\n",
           axioven_v1_source(rejected.file), rejected.line, rejected.column, rejected.status);

    AxiovenResult last = axioven_v1_call(80, 5);
    if (last.status != AXIOVEN_OK || last.value != 75) return 3;
    printf("%" PRId64 "\n", last.value);
    return 0;
}
