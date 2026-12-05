#include <pthread.h>

typedef struct hsy_scope_entry {
    void* block;
    void (*finish)(void*);
} hsy_scope_entry;

typedef struct hsy_scope {
    hsy_scope_entry* items;
    size_t len;
    size_t cap;
} hsy_scope;

