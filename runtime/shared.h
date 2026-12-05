typedef struct hsy_rc hsy_rc;
struct hsy_rc {
    size_t count;
    uint8_t color;
    uint8_t buffered;
    void (*children)(hsy_rc*, void (*)(hsy_rc*));
    void (*release)(hsy_rc*);
};

