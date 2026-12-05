#include <time.h>

/* Takes a message without waiting: 1 when one came, 2 when none ever will, 0 otherwise. */
static int hsy_chan_try_receive(hsy_chan* c, void* out) {
    pthread_mutex_lock(&c->lock);
    hsy_chan_node* node = c->head;
    if (node) {
        c->head = node->next;
        if (!c->head) c->tail = NULL;
        memcpy(out, node->data, c->item_size);
    }
    int found = node ? 1 : c->senders ? 0 : 2;
    pthread_mutex_unlock(&c->lock);
    free(node);
    return found;
}

static void hsy_chan_watch(hsy_chan* c, hsy_watch* w) {
    pthread_mutex_lock(&c->lock);
    w->next = c->watchers;
    c->watchers = w;
    pthread_mutex_unlock(&c->lock);
}

static void hsy_chan_unwatch(hsy_chan* c, hsy_watch* w) {
    pthread_mutex_lock(&c->lock);
    for (hsy_watch** at = &c->watchers; *at; at = &(*at)->next) {
        if (*at == w) {
            *at = w->next;
            break;
        }
    }
    pthread_mutex_unlock(&c->lock);
}

/* A time limit in nanoseconds, from `time.sleep(duration, unit)`, the unit in nanoseconds. */
HSY_UNUSED static int64_t hsy_select_limit(double duration, int64_t unit) {
    return duration > 0 ? (int64_t)(duration * (double)unit) : 0;
}

/* Waits for the first of `n` channels to give a message or to lose its last sender, at most
   `limit` nanoseconds (no limit when negative, no wait when 0). Gives that channel's index,
   with `*got` set when a message came, or `n` when the time ran out. */
static size_t hsy_select(hsy_chan** chans, void** outs, size_t n, int64_t limit, bool* got) {
    static __thread uint64_t seed;
    if (!seed) seed = (uint64_t)(uintptr_t)&seed ^ (uint64_t)time(NULL) ^ 0x9e3779b97f4a7c15u;
    seed ^= seed << 13;
    seed ^= seed >> 7;
    seed ^= seed << 17;
    size_t first = (size_t)(seed % n);
    struct timespec deadline;
    if (limit > 0) {
        clock_gettime(CLOCK_REALTIME, &deadline);
        int64_t ns = deadline.tv_nsec + limit % 1000000000;
        deadline.tv_sec += (time_t)(limit / 1000000000 + ns / 1000000000);
        deadline.tv_nsec = (long)(ns % 1000000000);
    }
    hsy_waiter waiter;
    pthread_mutex_init(&waiter.lock, NULL);
    pthread_cond_init(&waiter.ready, NULL);
    hsy_watch* watches = hsy_alloc(n * sizeof *watches);
    for (size_t i = 0; i < n; i++) {
        watches[i].waiter = &waiter;
        hsy_chan_watch(chans[i], &watches[i]);
    }
    size_t which = n;
    for (;;) {
        pthread_mutex_lock(&waiter.lock);
        waiter.woken = false;
        pthread_mutex_unlock(&waiter.lock);
        for (size_t k = 0; k < n && which == n; k++) {
            size_t i = (first + k) % n;
            int found = hsy_chan_try_receive(chans[i], outs[i]);
            if (found) {
                which = i;
                *got = found == 1;
            }
        }
        if (which < n || limit == 0) break;
        bool late = false;
        pthread_mutex_lock(&waiter.lock);
        while (!waiter.woken && !late) {
            if (limit < 0) pthread_cond_wait(&waiter.ready, &waiter.lock);
            else late = pthread_cond_timedwait(&waiter.ready, &waiter.lock, &deadline) == ETIMEDOUT;
        }
        pthread_mutex_unlock(&waiter.lock);
        if (late) break;
    }
    for (size_t i = 0; i < n; i++) hsy_chan_unwatch(chans[i], &watches[i]);
    free(watches);
    pthread_mutex_destroy(&waiter.lock);
    pthread_cond_destroy(&waiter.ready);
    return which;
}

