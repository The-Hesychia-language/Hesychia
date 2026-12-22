enum { HSY_BLACK, HSY_GRAY, HSY_WHITE, HSY_PURPLE };
/* Per thread, as `shared` values are: nothing that holds one goes to another thread. */
static _Thread_local hsy_rc** hsy_roots;
static _Thread_local size_t hsy_root_count, hsy_root_cap;
static _Thread_local int hsy_collecting;

HSY_UNUSED static void hsy_rc_no_children(hsy_rc* s, void (*f)(hsy_rc*)) { (void)s; (void)f; }
HSY_UNUSED static void hsy_rc_no_release(hsy_rc* s) { (void)s; }
static void hsy_collect_cycles(void);
static void hsy_rc_suspect(hsy_rc* s);

HSY_UNUSED static void hsy_rc_inc(hsy_rc* s) {
    s->count++;
    s->color = HSY_BLACK;
}

static void hsy_rc_dec(hsy_rc* s) {
    if (hsy_collecting) return;
    if (--s->count == 0) {
        HSY_HELD(s, s->size);
        s->color = HSY_BLACK;
        s->release(s);
        if (!s->buffered) free(s);
        return;
    }
    hsy_rc_suspect(s);
}

/* `s` lost an owner, or its last name was moved into another value: it may now only be held by
   a cycle, which the next collection finds out. */
static void hsy_rc_suspect(hsy_rc* s) {
    if (s->color == HSY_PURPLE) return;
    s->color = HSY_PURPLE;
    if (s->buffered) return;
    s->buffered = 1;
    if (hsy_root_count == hsy_root_cap) {
        hsy_root_cap = hsy_root_cap ? 2 * hsy_root_cap : 64;
        hsy_roots = hsy_realloc(hsy_roots, hsy_root_cap * sizeof *hsy_roots);
    }
    hsy_roots[hsy_root_count++] = s;
    if (hsy_root_count >= 4096) hsy_collect_cycles();
}

static void hsy_mark_gray(hsy_rc* s);
static void hsy_gray_child(hsy_rc* t) { t->count--; hsy_mark_gray(t); }
static void hsy_mark_gray(hsy_rc* s) {
    if (s->color == HSY_GRAY) return;
    s->color = HSY_GRAY;
    s->children(s, hsy_gray_child);
}

static void hsy_scan_black(hsy_rc* s);
static void hsy_black_child(hsy_rc* t) {
    t->count++;
    if (t->color != HSY_BLACK) hsy_scan_black(t);
}
static void hsy_scan_black(hsy_rc* s) {
    s->color = HSY_BLACK;
    s->children(s, hsy_black_child);
}

static void hsy_scan(hsy_rc* s) {
    if (s->color != HSY_GRAY) return;
    if (s->count > 0) {
        hsy_scan_black(s);
        return;
    }
    s->color = HSY_WHITE;
    s->children(s, hsy_scan);
}

static _Thread_local hsy_rc** hsy_white;
static _Thread_local size_t hsy_white_count, hsy_white_cap;
static void hsy_collect_white(hsy_rc* s) {
    if (s->color != HSY_WHITE || s->buffered) return;
    s->color = HSY_BLACK;
    s->children(s, hsy_collect_white);
    if (hsy_white_count == hsy_white_cap) {
        hsy_white_cap = hsy_white_cap ? 2 * hsy_white_cap : 64;
        hsy_white = hsy_realloc(hsy_white, hsy_white_cap * sizeof *hsy_white);
    }
    hsy_white[hsy_white_count++] = s;
}

static void hsy_collect_cycles(void) {
    size_t kept = 0;
    for (size_t i = 0; i < hsy_root_count; i++) {
        hsy_rc* s = hsy_roots[i];
        if (s->color == HSY_PURPLE && s->count > 0) {
            hsy_mark_gray(s);
            hsy_roots[kept++] = s;
        } else {
            s->buffered = 0;
            if (s->color == HSY_BLACK && s->count == 0) free(s);
        }
    }
    hsy_root_count = 0;
    for (size_t i = 0; i < kept; i++) hsy_scan(hsy_roots[i]);
    for (size_t i = 0; i < kept; i++) {
        hsy_roots[i]->buffered = 0;
        hsy_collect_white(hsy_roots[i]);
    }
    // The values of a garbage cycle are released without counting: they all go.
    hsy_collecting = 1;
    for (size_t i = 0; i < hsy_white_count; i++) {
        HSY_HELD(hsy_white[i], hsy_white[i]->size);
        hsy_white[i]->release(hsy_white[i]);
    }
    hsy_collecting = 0;
    for (size_t i = 0; i < hsy_white_count; i++) free(hsy_white[i]);
    hsy_white_count = 0;
}

HSY_UNUSED static void hsy_shared_exit(void) {
    hsy_collect_cycles();
    free(hsy_roots);
    free(hsy_white);
    hsy_roots = hsy_white = NULL;
    hsy_root_cap = hsy_white_cap = 0;
}

