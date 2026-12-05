HSY_UNUSED static void hsy_scope_add(hsy_scope* s, void* block, void (*finish)(void*)) {
    if (s->len == s->cap) {
        s->cap = s->cap ? 2 * s->cap : 4;
        s->items = hsy_realloc(s->items, s->cap * sizeof *s->items);
    }
    s->items[s->len++] = (hsy_scope_entry){block, finish};
}

/* Waits for every thread of the scope not joined yet, and releases them all. */
HSY_UNUSED static void hsy_scope_end(hsy_scope* s) {
    for (size_t i = 0; i < s->len; i++) s->items[i].finish(s->items[i].block);
    free(s->items);
    s->items = NULL;
    s->len = s->cap = 0;
}

