/* A thread waiting in a `select`, woken by any of the channels it watches. */
typedef struct hsy_waiter {
    pthread_mutex_t lock;
    pthread_cond_t ready;
    bool woken;
} hsy_waiter;

typedef struct hsy_watch {
    hsy_waiter* waiter;
    struct hsy_watch* next;
} hsy_watch;

typedef struct hsy_chan_node {
    struct hsy_chan_node* next;
    max_align_t data[];
} hsy_chan_node;

typedef struct hsy_chan {
    pthread_mutex_t lock;
    pthread_cond_t ready;
    hsy_chan_node* head;
    hsy_chan_node* tail;
    size_t senders;
    bool receiving;
    size_t item_size;
    void (*drop_item)(void*);
    hsy_watch* watchers;
} hsy_chan;

HSY_UNUSED static hsy_chan* hsy_chan_new(size_t item_size, void (*drop_item)(void*)) {
    hsy_chan* c = hsy_alloc(sizeof *c);
    pthread_mutex_init(&c->lock, NULL);
    pthread_cond_init(&c->ready, NULL);
    c->head = c->tail = NULL;
    c->senders = 1;
    c->receiving = true;
    c->item_size = item_size;
    c->drop_item = drop_item;
    c->watchers = NULL;
    return c;
}

/* With the lock held: tells the threads waiting in a `select` that something changed. */
static void hsy_chan_wake(hsy_chan* c) {
    for (hsy_watch* w = c->watchers; w; w = w->next) {
        pthread_mutex_lock(&w->waiter->lock);
        w->waiter->woken = true;
        pthread_cond_signal(&w->waiter->ready);
        pthread_mutex_unlock(&w->waiter->lock);
    }
}

/* With the lock held: gives it back, and frees the channel once both ends are gone. The queue is
   empty then: the receiver took what was left with it, and nothing is queued after. */
static void hsy_chan_release(hsy_chan* c) {
    bool ended = !c->senders && !c->receiving;
    pthread_mutex_unlock(&c->lock);
    if (!ended) return;
    pthread_mutex_destroy(&c->lock);
    pthread_cond_destroy(&c->ready);
    free(c);
}

HSY_UNUSED static void hsy_chan_send(hsy_chan* c, void* item) {
    pthread_mutex_lock(&c->lock);
    if (!c->receiving) {
        pthread_mutex_unlock(&c->lock);
        if (c->drop_item) c->drop_item(item);
        return;
    }
    hsy_chan_node* node = hsy_alloc(sizeof *node + c->item_size);
    memcpy(node->data, item, c->item_size);
    node->next = NULL;
    if (c->tail) c->tail->next = node; else c->head = node;
    c->tail = node;
    pthread_cond_signal(&c->ready);
    hsy_chan_wake(c);
    pthread_mutex_unlock(&c->lock);
}

HSY_UNUSED static bool hsy_chan_receive(hsy_chan* c, void* out) {
    pthread_mutex_lock(&c->lock);
    while (!c->head && c->senders) pthread_cond_wait(&c->ready, &c->lock);
    hsy_chan_node* node = c->head;
    if (node) {
        c->head = node->next;
        if (!c->head) c->tail = NULL;
        memcpy(out, node->data, c->item_size);
    }
    pthread_mutex_unlock(&c->lock);
    bool received = node != NULL;
    free(node);
    return received;
}

HSY_UNUSED static void hsy_chan_add_sender(hsy_chan* c) {
    pthread_mutex_lock(&c->lock);
    c->senders++;
    pthread_mutex_unlock(&c->lock);
}

HSY_UNUSED static void hsy_chan_drop_sender(hsy_chan* c) {
    pthread_mutex_lock(&c->lock);
    c->senders--;
    pthread_cond_broadcast(&c->ready);
    hsy_chan_wake(c);
    hsy_chan_release(c);
}

HSY_UNUSED static void hsy_chan_drop_receiver(hsy_chan* c) {
    pthread_mutex_lock(&c->lock);
    c->receiving = false;
    hsy_chan_node* node = c->head;
    c->head = c->tail = NULL;
    void (*drop_item)(void*) = c->drop_item;
    hsy_chan_release(c);
    /* Without the lock: a message may hold a sender of this very channel, which takes it, and
       frees the channel when it is the last. */
    while (node) {
        hsy_chan_node* next = node->next;
        if (drop_item) drop_item(node->data);
        free(node);
        node = next;
    }
}

