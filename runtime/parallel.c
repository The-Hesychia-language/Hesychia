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

/* The threads that run `parallel for`, one per core but the caller's, started at the first
   loop and kept for the rest of the program. A loop cuts its items into four slices per
   core, so that a slow core (Apple's chips have both kinds) or a busy one takes fewer of them;
   the caller and the threads take slices until none is left, then the caller waits for the
   last ones to end. A loop started while another runs (in a slice, or in another thread)
   starts threads of its own, as before the pool. */
typedef struct {
    pthread_mutex_t lock;
    pthread_cond_t work;
    pthread_cond_t done;
    hsy_slice* slices;
    size_t count;   /* slices of the current loop */
    size_t next;    /* the next slice to take */
    size_t running; /* slices taken and not ended */
    size_t threads;
    bool stop;      /* the program ends: the threads do too */
    pthread_t* ids;
} hsy_pool_t;
static hsy_pool_t hsy_pool = {PTHREAD_MUTEX_INITIALIZER, PTHREAD_COND_INITIALIZER, PTHREAD_COND_INITIALIZER, NULL, 0, 0, 0, 0, false, NULL};
static pthread_mutex_t hsy_pool_busy = PTHREAD_MUTEX_INITIALIZER;
static pthread_once_t hsy_pool_started = PTHREAD_ONCE_INIT;

/* Takes the next slice and runs it, the pool's lock held on entry and on return; false when
   no slice is left. */
static bool hsy_pool_take(void) {
    if (hsy_pool.next >= hsy_pool.count) return false;
    hsy_slice* s = &hsy_pool.slices[hsy_pool.next++];
    hsy_pool.running += 1;
    pthread_mutex_unlock(&hsy_pool.lock);
    s->run(s->frame, s->lo, s->hi);
    pthread_mutex_lock(&hsy_pool.lock);
    hsy_pool.running -= 1;
    if (hsy_pool.next >= hsy_pool.count && hsy_pool.running == 0) pthread_cond_signal(&hsy_pool.done);
    return true;
}

static void* hsy_pool_thread(void* unused) {
    (void)unused;
    pthread_mutex_lock(&hsy_pool.lock);
    while (!hsy_pool.stop) {
        if (!hsy_pool_take()) pthread_cond_wait(&hsy_pool.work, &hsy_pool.lock);
    }
    pthread_mutex_unlock(&hsy_pool.lock);
    return NULL;
}

/* When the program ends: the threads end first, rather than being cut wherever they wait. Not
   while a loop runs, as when its body calls `os.exit`. */
static void hsy_pool_end(void) {
    if (pthread_mutex_trylock(&hsy_pool_busy) != 0) return;
    pthread_mutex_lock(&hsy_pool.lock);
    hsy_pool.stop = true;
    pthread_cond_broadcast(&hsy_pool.work);
    pthread_mutex_unlock(&hsy_pool.lock);
    for (size_t i = 0; i < hsy_pool.threads; i++) pthread_join(hsy_pool.ids[i], NULL);
    free(hsy_pool.ids);
}

static void hsy_pool_start(void) {
    size_t k = hsy_cores();
    hsy_pool.ids = hsy_alloc(k * sizeof *hsy_pool.ids);
    for (size_t i = 1; i < k; i++) {
        if (pthread_create(&hsy_pool.ids[hsy_pool.threads], NULL, hsy_pool_thread, NULL) != 0) break;
        hsy_pool.threads += 1;
    }
    atexit(hsy_pool_end);
}

/* Each slice on a thread of its own, for a loop that starts while the pool is busy. */
static void hsy_parallel_spawn(hsy_slice* slices, size_t k) {
    pthread_t* ids = hsy_alloc(k * sizeof *ids);
    for (size_t i = 1; i < k; i++) {
        if (pthread_create(&ids[i], NULL, hsy_slice_run, &slices[i])) hsy_panic("a thread could not be started");
    }
    hsy_slice_run(&slices[0]);
    for (size_t i = 1; i < k; i++) pthread_join(ids[i], NULL);
    free(ids);
}

static void hsy_parallel(size_t n, void (*run)(void*, size_t, size_t), void* frame) {
    size_t k = hsy_cores();
    if (k > n) k = n;
    if (k <= 1) {
        if (n) run(frame, 0, n);
        return;
    }
    bool busy = pthread_mutex_trylock(&hsy_pool_busy) != 0;
    if (!busy) k = k * 4 < n ? k * 4 : n;
    hsy_slice* slices = hsy_alloc(k * sizeof *slices);
    for (size_t i = 0; i < k; i++) slices[i] = (hsy_slice){run, frame, n * i / k, n * (i + 1) / k};
    if (busy) {
        hsy_parallel_spawn(slices, k);
        free(slices);
        return;
    }
    pthread_once(&hsy_pool_started, hsy_pool_start);
    pthread_mutex_lock(&hsy_pool.lock);
    hsy_pool.slices = slices;
    hsy_pool.count = k;
    hsy_pool.next = 0;
    pthread_cond_broadcast(&hsy_pool.work);
    while (hsy_pool_take()) {
    }
    while (hsy_pool.running > 0) pthread_cond_wait(&hsy_pool.done, &hsy_pool.lock);
    hsy_pool.slices = NULL;
    hsy_pool.count = 0;
    hsy_pool.next = 0;
    pthread_mutex_unlock(&hsy_pool.lock);
    pthread_mutex_unlock(&hsy_pool_busy);
    free(slices);
}
