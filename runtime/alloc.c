HSY_UNUSED static void* hsy_alloc(size_t size) {
    HSY_MADE(size);
    void* p = malloc(size ? size : 1);
    if (!p) hsy_panic("out of memory");
    return p;
}

HSY_UNUSED static void* hsy_realloc(void* old, size_t size) {
    HSY_MADE(size);
    void* p = realloc(old, size ? size : 1);
    if (!p) hsy_panic("out of memory");
    return p;
}

