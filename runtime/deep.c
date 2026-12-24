/* A type that holds itself, through a `heap` or a `vector`, makes chains and trees as deep as the
   program likes, deeper than the stack can follow. Releasing, copying and visiting them go on by
   recursion up to `HSY_DEEP`; the blocks met there wait in a list, and are done once the first
   call has come back. `run` takes the `n` items of the block `from`; `to` is where a copy goes,
   or the function a visit calls. */
typedef void (*hsy_deep_run)(void* from, void* to, size_t n);
typedef struct hsy_deep_block { hsy_deep_run run; void* from; void* to; size_t n; } hsy_deep_block;
typedef struct hsy_deep { hsy_deep_block* waiting; size_t len, cap; unsigned depth; } hsy_deep;
#define HSY_DEEP 200
/* One each: a `drop` may copy a value, which is whole when it gets it. */
HSY_UNUSED static _Thread_local hsy_deep hsy_deep_drops, hsy_deep_copies, hsy_deep_visits;

HSY_UNUSED static void hsy_deep_do(hsy_deep* d, hsy_deep_run run, void* from, void* to, size_t n) {
    if (d->depth >= HSY_DEEP) {
        if (d->len == d->cap) {
            d->cap = d->cap ? 2 * d->cap : 64;
            d->waiting = hsy_realloc(d->waiting, d->cap * sizeof *d->waiting);
        }
        d->waiting[d->len++] = (hsy_deep_block){run, from, to, n};
        return;
    }
    d->depth++;
    run(from, to, n);
    if (d->depth == 1 && d->cap) {
        while (d->len > 0) {
            hsy_deep_block next = d->waiting[--d->len];
            next.run(next.from, next.to, next.n);
        }
        free(d->waiting);
        d->waiting = NULL;
        d->cap = 0;
    }
    d->depth--;
}
