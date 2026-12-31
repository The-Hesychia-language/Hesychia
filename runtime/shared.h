typedef struct hsy_rc hsy_rc;
struct hsy_rc {
    size_t count;
    uint8_t color;
    uint8_t buffered;
    uint8_t shown;    /* being written by an f-string: a cycle comes back here */
    uint8_t garbage;  /* being released with the cycle that holds it */
    void (*children)(hsy_rc*, void (*)(hsy_rc*));
    void (*release)(hsy_rc*);
    size_t size;
};
/* Given to `children`, asks for the `drop` of each value that holds `shared` ones, instead of a
   visit: those of a cycle all run before anything of it is released. */
HSY_UNUSED static void hsy_rc_ended(hsy_rc* s) { (void)s; }
/* A thread that ends collects the cycles it made: its candidates are its own. */
static void hsy_shared_exit(void);
#define HSY_THREAD_END() hsy_shared_exit()

/* The bytes this thread has asked for since it last collected its cycles: a few cycles that hold
   much are collected as well as many small ones. */
static _Thread_local size_t hsy_made;
#define HSY_MADE(size) (hsy_made += (size))

/* A place lent to a call, a loop or a `match`, in a program that has `shared` values: several
   names can lead to the value that holds it, so the borrow checker alone cannot tell that it
   stays. Each is kept in a list on the stack while it is in use; releasing or replacing the
   memory around it stops the program instead of leaving it dangling. `inside` marks a place
   inside an `Optional` or an enum, which giving the whole another case also ends. */
typedef struct hsy_pin {
    const void* at;
    bool inside;
    struct hsy_pin* up;
} hsy_pin;
static _Thread_local hsy_pin* hsy_pins;

HSY_UNUSED static void hsy_pin_end(hsy_pin* p) { hsy_pins = p->up; }
/* Ended by itself when its block is left, however that happens. */
#define HSY_PIN(name, place, in) \
    __attribute__((cleanup(hsy_pin_end))) hsy_pin name = {(place), (in), hsy_pins}; hsy_pins = &name

HSY_UNUSED static void hsy_check_pins(const void* from, size_t size, bool replaced) {
    for (hsy_pin* p = hsy_pins; p; p = p->up) {
        if ((uintptr_t)p->at - (uintptr_t)from < size && (p->inside || !replaced))
            hsy_panic("a value reached through `shared` was changed while in use: use a `.copy()` of it");
    }
}
/* Before `size` bytes at `from` are released, or their items moved. */
#define HSY_HELD(from, size) do { if (hsy_pins) hsy_check_pins((from), (size), false); } while (0)
/* Before the value there is given another one in place. */
#define HSY_REPLACED(from, size) do { if (hsy_pins) hsy_check_pins((from), (size), true); } while (0)
HSY_UNUSED __attribute__((noreturn)) static void hsy_absent(void) {
    hsy_panic("a value reached through `shared` became `None` after its test");
}

