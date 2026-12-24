#include <stdatomic.h>
#ifdef _WIN32
#include <windows.h>
#else
#include <sys/mman.h>
#include <unistd.h>
#endif
typedef struct hsy_page { struct hsy_page* next; size_t size; size_t used; } hsy_page;
typedef struct { void* value; void (*release)(void*); } hsy_arena_entry;
typedef struct {
    hsy_page* pages;
    size_t page;
    hsy_arena_entry* entries;
    size_t count, cap;
    uint64_t generation;
} hsy_arena;
/* Each arena, and each `reset`, takes a new number: a `Ref` made before it no longer matches. */
static uint64_t hsy_arena_next_generation(void) {
    static _Atomic uint64_t last = 0;
    return atomic_fetch_add(&last, 1) + 1;
}
static size_t hsy_system_page(void) {
#ifdef _WIN32
    SYSTEM_INFO info;
    GetSystemInfo(&info);
    return info.dwPageSize;
#else
    return (size_t)sysconf(_SC_PAGESIZE);
#endif
}
static hsy_page* hsy_page_new(size_t size) {
#ifdef _WIN32
    void* memory = VirtualAlloc(NULL, size, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
#else
    void* memory = mmap(NULL, size, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (memory == MAP_FAILED) memory = NULL;
#endif
    if (!memory) {
        hsy_panic("out of memory");
    }
    hsy_page* page = (hsy_page*)memory;
    page->next = NULL;
    page->size = size;
    page->used = sizeof(hsy_page);
    return page;
}
static void hsy_page_free(hsy_page* page) {
#ifdef _WIN32
    VirtualFree(page, 0, MEM_RELEASE);
#else
    munmap(page, page->size);
#endif
}
/* `size` rounded up to whole system pages. */
static size_t hsy_whole_pages(size_t size) {
    size_t unit = hsy_system_page();
    return (size + unit - 1) / unit * unit;
}
uint8_t* hsy_arena_new(size_t page);
uint8_t* hsy_arena_new(size_t page) {
    hsy_arena* a = (hsy_arena*)calloc(1, sizeof(hsy_arena));
    if (!a) hsy_panic("out of memory");
    a->page = hsy_whole_pages(page < sizeof(hsy_page) * 2 ? sizeof(hsy_page) * 2 : page);
    a->pages = hsy_page_new(a->page);
    a->generation = hsy_arena_next_generation();
    return (uint8_t*)a;
}
/* Where the next bytes of `page` go: an address that is a multiple of `align`, which may be more
   than the page itself is aligned to. */
static size_t hsy_page_next(const hsy_page* page, size_t align) {
    uintptr_t base = (uintptr_t)page;
    return (size_t)(((base + page->used + align - 1) & ~(uintptr_t)(align - 1)) - base);
}
uint8_t* hsy_arena_bytes(uint8_t* arena, size_t count, size_t align);
uint8_t* hsy_arena_bytes(uint8_t* arena, size_t count, size_t align) {
    hsy_arena* a = (hsy_arena*)arena;
    if (align == 0 || (align & (align - 1)) != 0) {
        hsy_panic("mem: an alignment is a power of two");
    }
    if (count > (size_t)-1 / 4 || align > (size_t)-1 / 4) hsy_panic("mem: more bytes asked for than there can be");
    hsy_page* page = a->pages;
    size_t at = hsy_page_next(page, align);
    if (at + count > page->size || at < page->used) {
        /* A new page, large enough for this request when it is larger than a page. */
        size_t need = sizeof(hsy_page) + align + count;
        if (need < count) hsy_panic("more bytes asked for than there can be");
        hsy_page* fresh = hsy_page_new(need > a->page ? hsy_whole_pages(need) : a->page);
        fresh->next = a->pages;
        a->pages = fresh;
        page = fresh;
        at = hsy_page_next(page, align);
    }
    page->used = at + count;
    return (uint8_t*)page + at;
}
/* Records a value put in the arena that owns memory, released by `reset`. */
void hsy_arena_keep(uint8_t* arena, void* value, void (*release)(void*));
void hsy_arena_keep(uint8_t* arena, void* value, void (*release)(void*)) {
    hsy_arena* a = (hsy_arena*)arena;
    if (a->count == a->cap) {
        size_t cap = a->cap ? a->cap * 2 : 16;
        hsy_arena_entry* grown = (hsy_arena_entry*)realloc(a->entries, cap * sizeof(hsy_arena_entry));
        if (!grown) hsy_panic("out of memory");
        a->entries = grown;
        a->cap = cap;
    }
    a->entries[a->count].value = value;
    a->entries[a->count].release = release;
    a->count += 1;
}
/* Releases what the arena holds, newest first, and gives back every page but the first. */
void hsy_arena_reset(uint8_t* arena);
void hsy_arena_reset(uint8_t* arena) {
    hsy_arena* a = (hsy_arena*)arena;
    while (a->count > 0) {
        a->count -= 1;
        a->entries[a->count].release(a->entries[a->count].value);
    }
    while (a->pages->next) {
        hsy_page* next = a->pages->next;
        hsy_page_free(a->pages);
        a->pages = next;
    }
    a->pages->used = sizeof(hsy_page);
    a->generation = hsy_arena_next_generation();
}
uint64_t hsy_arena_generation(uint8_t* arena);
uint64_t hsy_arena_generation(uint8_t* arena) { return ((hsy_arena*)arena)->generation; }
/* Item `index` of a block `at` of `count` items handed out at `generation`: the place, once
   the arena is known to still hold it. */
void* hsy_arena_at(uint8_t* arena, uint64_t generation, void* at, size_t count, size_t index, size_t size);
void* hsy_arena_at(uint8_t* arena, uint64_t generation, void* at, size_t count, size_t index, size_t size) {
    if (((hsy_arena*)arena)->generation != generation) {
        hsy_panic("mem: this `Ref` belongs to another arena, or to one reset since");
    }
    if (index >= count) {
        char text[96];
        snprintf(text, sizeof text, "mem: index %zu is out of bounds for a `Ref` of %zu", index, count);
        hsy_panic(text);
    }
    return (uint8_t*)at + index * size;
}
void hsy_arena_free(uint8_t* arena);
void hsy_arena_free(uint8_t* arena) {
    hsy_arena* a = (hsy_arena*)arena;
    hsy_arena_reset(arena);
    hsy_page_free(a->pages);
    free(a->entries);
    free(a);
}
/* The bytes handed out, and the bytes taken from the system. */
size_t hsy_arena_used(uint8_t* arena);
size_t hsy_arena_used(uint8_t* arena) {
    size_t total = 0;
    for (hsy_page* p = ((hsy_arena*)arena)->pages; p; p = p->next) total += p->used - sizeof(hsy_page);
    return total;
}
size_t hsy_arena_reserved(uint8_t* arena);
size_t hsy_arena_reserved(uint8_t* arena) {
    size_t total = 0;
    for (hsy_page* p = ((hsy_arena*)arena)->pages; p; p = p->next) total += p->size;
    return total;
}
