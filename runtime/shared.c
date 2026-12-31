enum { HSY_BLACK, HSY_GRAY, HSY_WHITE, HSY_PURPLE };
/* Values waiting to be looked at: a graph is walked with a list rather than by recursion, as a
   chain of `shared` values can be longer than the stack is deep. */
typedef struct hsy_rc_list { hsy_rc** items; size_t len, cap; } hsy_rc_list;
/* Per thread, as `shared` values are: nothing that holds one goes to another thread. */
static _Thread_local hsy_rc_list hsy_roots, hsy_walk, hsy_white, hsy_unreleased;
static _Thread_local unsigned hsy_releasing;
static _Thread_local bool hsy_collecting;
/* Cycles are collected once there are this many candidates, or once this many bytes were asked
   for. A collection visits the values its candidates reach: both limits grow with those that stay,
   so that a large graph in use is not visited again for each few values added to it. */
enum { HSY_ROOTS = 4096, HSY_BYTES = 64 << 20, HSY_BYTES_EACH = 256 };
static _Thread_local size_t hsy_roots_limit = HSY_ROOTS, hsy_made_limit = HSY_BYTES;
static _Thread_local size_t hsy_visited;

static void hsy_rc_add(hsy_rc_list* list, hsy_rc* s) {
    if (list->len == list->cap) {
        list->cap = list->cap ? 2 * list->cap : 64;
        list->items = hsy_realloc(list->items, list->cap * sizeof *list->items);
    }
    list->items[list->len++] = s;
}

HSY_UNUSED static void hsy_rc_no_children(hsy_rc* s, void (*f)(hsy_rc*)) { (void)s; (void)f; }
HSY_UNUSED static void hsy_rc_no_release(hsy_rc* s) { (void)s; }
static void hsy_collect_cycles(void);

/* A new block of `size` bytes with one owner, its value still to be written. Cycles are
   collected here and when a thread ends, never while a value is released or cycles are collected,
   as when a `drop` makes `shared` values: the collector would walk through, and free, what is half
   released. */
HSY_UNUSED static void* hsy_rc_new(size_t size, void (*children)(hsy_rc*, void (*)(hsy_rc*)), void (*release)(hsy_rc*)) {
    if (hsy_roots.len >= hsy_roots_limit || (hsy_made >= hsy_made_limit && hsy_roots.len > 0)) {
        if (hsy_releasing == 0 && !hsy_collecting) hsy_collect_cycles();
    }
    hsy_rc* s = hsy_alloc(size);
    *s = (hsy_rc){.count = 1, .color = HSY_BLACK, .children = children, .release = release, .size = size};
    return s;
}

HSY_UNUSED static void hsy_rc_inc(hsy_rc* s) {
    s->count++;
    s->color = HSY_BLACK;
}

/* `s` lost an owner, or its last name was moved into another value: it may now only be held by
   a cycle, which the next collection finds out. */
static void hsy_rc_suspect(hsy_rc* s) {
    if (s->color == HSY_PURPLE || s->garbage) return;
    s->color = HSY_PURPLE;
    if (s->buffered) return;
    s->buffered = 1;
    hsy_rc_add(&hsy_roots, s);
}

static void hsy_rc_release(hsy_rc* s) {
    hsy_releasing++;
    s->release(s);
    hsy_releasing--;
    if (!s->buffered) free(s);
}

HSY_UNUSED static void hsy_rc_dec(hsy_rc* s) {
    s->count--;
    if (s->garbage) return;
    if (s->count > 0) {
        hsy_rc_suspect(s);
        return;
    }
    HSY_HELD(s, s->size);
    s->color = HSY_BLACK;
    /* Releasing the head of a long chain releases the next, and so on: past some depth, the
       rest waits for the first to be done rather than using up the stack. */
    if (hsy_releasing >= 200) {
        hsy_rc_add(&hsy_unreleased, s);
        return;
    }
    hsy_rc_release(s);
    if (hsy_releasing == 0) {
        while (hsy_unreleased.len > 0) hsy_rc_release(hsy_unreleased.items[--hsy_unreleased.len]);
    }
}

static void hsy_gray_child(hsy_rc* t) {
    t->count--;
    if (t->color == HSY_GRAY) return;
    t->color = HSY_GRAY;
    hsy_visited++;
    hsy_rc_add(&hsy_walk, t);
}
static void hsy_mark_gray(hsy_rc* s) {
    if (s->color == HSY_GRAY) return;
    s->color = HSY_GRAY;
    hsy_visited++;
    hsy_rc_add(&hsy_walk, s);
    while (hsy_walk.len > 0) {
        hsy_rc* t = hsy_walk.items[--hsy_walk.len];
        t->children(t, hsy_gray_child);
    }
}

static void hsy_black_child(hsy_rc* t) {
    t->count++;
    if (t->color == HSY_BLACK) return;
    t->color = HSY_BLACK;
    hsy_rc_add(&hsy_walk, t);
}
/* Runs inside `hsy_scan`: what that one has left to look at stays below `base`. */
static void hsy_scan_black(hsy_rc* s) {
    size_t base = hsy_walk.len;
    s->color = HSY_BLACK;
    hsy_rc_add(&hsy_walk, s);
    while (hsy_walk.len > base) {
        hsy_rc* t = hsy_walk.items[--hsy_walk.len];
        t->children(t, hsy_black_child);
    }
}

static void hsy_scan_child(hsy_rc* t) {
    if (t->color == HSY_GRAY) hsy_rc_add(&hsy_walk, t);
}
static void hsy_scan(hsy_rc* s) {
    hsy_scan_child(s);
    while (hsy_walk.len > 0) {
        hsy_rc* t = hsy_walk.items[--hsy_walk.len];
        if (t->color != HSY_GRAY) continue;
        if (t->count > 0) {
            hsy_scan_black(t);
            continue;
        }
        t->color = HSY_WHITE;
        t->children(t, hsy_scan_child);
    }
}

static void hsy_white_child(hsy_rc* t) {
    if (t->color != HSY_WHITE || t->buffered) return;
    t->color = HSY_BLACK;
    hsy_rc_add(&hsy_white, t);
}
static void hsy_collect_white(hsy_rc* s) {
    size_t next = hsy_white.len;
    hsy_white_child(s);
    for (; next < hsy_white.len; next++) hsy_white.items[next]->children(hsy_white.items[next], hsy_white_child);
}

static void hsy_count_child(hsy_rc* t) { t->count++; }

static void hsy_collect_cycles(void) {
    hsy_collecting = true;
    hsy_visited = 0;
    size_t kept = 0;
    hsy_rc** roots = hsy_roots.items;
    for (size_t i = 0; i < hsy_roots.len; i++) {
        hsy_rc* s = roots[i];
        if (s->color == HSY_PURPLE && s->count > 0) {
            hsy_mark_gray(s);
            roots[kept++] = s;
        } else {
            s->buffered = 0;
            if (s->color == HSY_BLACK && s->count == 0) free(s);
        }
    }
    hsy_roots.len = 0;
    for (size_t i = 0; i < kept; i++) hsy_scan(roots[i]);
    for (size_t i = 0; i < kept; i++) {
        roots[i]->buffered = 0;
        hsy_collect_white(roots[i]);
    }
    /* The values of a garbage cycle all go. Their owners are counted again first, as the values
       they share with the rest of the program lose them like any other. Every `drop` that can reach
       one of them runs before the first is released, and finds them whole. */
    for (size_t i = 0; i < hsy_white.len; i++) hsy_white.items[i]->garbage = 1;
    for (size_t i = 0; i < hsy_white.len; i++) hsy_white.items[i]->children(hsy_white.items[i], hsy_count_child);
    for (size_t i = 0; i < hsy_white.len; i++) hsy_white.items[i]->children(hsy_white.items[i], hsy_rc_ended);
    for (size_t i = 0; i < hsy_white.len; i++) {
        HSY_HELD(hsy_white.items[i], hsy_white.items[i]->size);
        hsy_white.items[i]->release(hsy_white.items[i]);
    }
    for (size_t i = 0; i < hsy_white.len; i++) {
        if (hsy_white.items[i]->count > 0) hsy_panic("a `drop` kept a `shared` value that was being released");
        free(hsy_white.items[i]);
    }
    size_t stay = hsy_visited - hsy_white.len;
    hsy_roots_limit = stay > HSY_ROOTS ? stay : HSY_ROOTS;
    hsy_made_limit = stay > HSY_BYTES / HSY_BYTES_EACH ? stay * HSY_BYTES_EACH : HSY_BYTES;
    hsy_made = 0;
    hsy_white.len = 0;
    hsy_collecting = false;
}

/* `mem.collect()`: nothing while a value is released, as in a `drop`. */
void hsy_shared_collect(void) {
    if (hsy_releasing > 0 || hsy_collecting) return;
    /* Again for the values that the ones collected were the last to hold. */
    do hsy_collect_cycles(); while (hsy_roots.len > 0);
}

HSY_UNUSED static void hsy_shared_exit(void) {
    /* Again for the values that the ones collected were the last to hold. */
    do hsy_collect_cycles(); while (hsy_roots.len > 0);
    hsy_rc_list* lists[] = {&hsy_roots, &hsy_walk, &hsy_white, &hsy_unreleased};
    for (size_t i = 0; i < sizeof lists / sizeof *lists; i++) {
        free(lists[i]->items);
        *lists[i] = (hsy_rc_list){0};
    }
}
