HSY_UNUSED static void hsy_thread_start(hsy_thread* t, bool scoped, void* (*run)(void*), void* frame) {
    t->owners = scoped ? 2 : 1;
    t->scoped = scoped;
    t->joined = t->taken = false;
    if (scoped) pthread_mutex_init(&t->lock, NULL);
    if (pthread_create(&t->id, NULL, run, frame)) hsy_panic("a thread could not be started");
}

/* Waits for the thread to end. Its own handle can reach it, through a channel. */
HSY_UNUSED static void hsy_thread_wait(hsy_thread* t) {
    if (pthread_equal(t->id, pthread_self())) hsy_panic("a thread cannot wait for itself");
    if (t->scoped) pthread_mutex_lock(&t->lock);
    if (!t->joined && pthread_join(t->id, NULL)) hsy_panic("a thread could not be waited for");
    t->joined = true;
    if (t->scoped) pthread_mutex_unlock(&t->lock);
}

/* One owner less; whether it was the last one, which releases the block. */
HSY_UNUSED static bool hsy_thread_leave(hsy_thread* t) {
    if (!t->scoped) return true;
    if (__atomic_sub_fetch(&t->owners, 1, __ATOMIC_ACQ_REL)) return false;
    pthread_mutex_destroy(&t->lock);
    return true;
}

