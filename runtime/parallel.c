#ifdef _WIN32
int pthread_num_processors_np(void);
#else
#include <unistd.h>
#endif

typedef struct hsy_slice {
    void (*run)(void*, size_t, size_t);
    void* frame;
    size_t lo;
    size_t hi;
} hsy_slice;

static void* hsy_slice_run(void* p) {
    hsy_slice* s = p;
    s->run(s->frame, s->lo, s->hi);
    return NULL;
}

static size_t hsy_cores(void) {
#ifdef _WIN32
    int n = pthread_num_processors_np();
#else
    long n = sysconf(_SC_NPROCESSORS_ONLN);
#endif
    return n > 0 ? (size_t)n : 1;
}

/* How many items `range(start, end, step)` has. */
HSY_UNUSED static size_t hsy_range_count(__int128 start, __int128 end, __int128 step) {
    if (step > 0) return end > start ? (size_t)((end - start + step - 1) / step) : 0;
    return start > end ? (size_t)((start - end - step - 1) / -step) : 0;
}

static void hsy_parallel(size_t n, void (*run)(void*, size_t, size_t), void* frame) {
    size_t k = hsy_cores();
    if (k > n) k = n;
    if (k <= 1) {
        if (n) run(frame, 0, n);
        return;
    }
    hsy_slice* slices = hsy_alloc(k * sizeof *slices);
    pthread_t* ids = hsy_alloc(k * sizeof *ids);
    for (size_t i = 0; i < k; i++) slices[i] = (hsy_slice){run, frame, n * i / k, n * (i + 1) / k};
    for (size_t i = 1; i < k; i++) {
        if (pthread_create(&ids[i], NULL, hsy_slice_run, &slices[i])) hsy_panic();
    }
    hsy_slice_run(&slices[0]);
    for (size_t i = 1; i < k; i++) pthread_join(ids[i], NULL);
    free(slices);
    free(ids);
}

