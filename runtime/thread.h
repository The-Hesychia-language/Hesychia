/* The first field of the block a `thread[T]` points to. A thread started by a `scope` has two
   owners, its handle and the scope: the last one to leave releases the block, and the result if
   no `join` took it. */
typedef struct hsy_thread {
    pthread_t id;
    pthread_mutex_t lock; /* scoped only: the handle and the scope may wait at once */
    int owners;
    bool scoped;
    bool joined;
    bool taken;
} hsy_thread;

