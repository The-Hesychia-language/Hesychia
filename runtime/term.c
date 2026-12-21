/* `term`: keys read as they are pressed, and escape sequences understood on Windows too. */

/* The character starting with `lead`, its other bytes read by `next`; U+FFFD when the bytes
   are not UTF-8. */
static int32_t hsy_term_decode(uint8_t lead, int (*next)(uint8_t*)) {
    int extra = lead < 0x80 ? 0 : (lead & 0xE0) == 0xC0 ? 1 : (lead & 0xF0) == 0xE0 ? 2 : (lead & 0xF8) == 0xF0 ? 3 : -1;
    if (extra < 0) return 0xFFFD;
    int32_t code = extra == 0 ? lead : lead & (0x3F >> extra);
    for (int i = 0; i < extra; i++) {
        uint8_t b;
        if (!next(&b) || (b & 0xC0) != 0x80) return 0xFFFD;
        code = (code << 6) | (b & 0x3F);
    }
    if (code > 0x10FFFF || (code >= 0xD800 && code <= 0xDFFF)) return 0xFFFD;
    return code;
}

#ifdef _WIN32
#include <windows.h>

static int hsy_term_next_byte(uint8_t* b) {
    DWORD got;
    return ReadFile(GetStdHandle(STD_INPUT_HANDLE), b, 1, &got, NULL) && got == 1;
}

/* A key from the console, without its line editing or echo; Ctrl-C comes as a key. */
static int32_t hsy_term_console_key(HANDLE in, DWORD mode, double timeout) {
    SetConsoleMode(in, mode & ~(DWORD)(ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT | ENABLE_PROCESSED_INPUT));
    ULONGLONG until = GetTickCount64() + (ULONGLONG)(timeout * 1000.0);
    int32_t got = -1;
    WCHAR high = 0;
    for (;;) {
        DWORD wait = INFINITE;
        if (timeout > 0.0) {
            ULONGLONG now = GetTickCount64();
            if (now >= until) break;
            wait = (DWORD)(until - now);
        }
        if (WaitForSingleObject(in, wait) != WAIT_OBJECT_0) break;
        INPUT_RECORD record;
        DWORD read;
        if (!ReadConsoleInputW(in, &record, 1, &read) || read == 0) break;
        if (record.EventType != KEY_EVENT || !record.Event.KeyEvent.bKeyDown) continue;
        WCHAR c = record.Event.KeyEvent.uChar.UnicodeChar;
        if (c == 0) continue;
        if (c >= 0xD800 && c <= 0xDBFF) { high = c; continue; }
        if (c >= 0xDC00 && c <= 0xDFFF) {
            if (!high) continue;
            got = 0x10000 + ((high - 0xD800) << 10) + (c - 0xDC00);
        } else {
            got = c == '\r' ? '\n' : c;
        }
        break;
    }
    SetConsoleMode(in, mode);
    return got;
}

int32_t hsy_term_key(double timeout);
int32_t hsy_term_key(double timeout) {
    HANDLE in = GetStdHandle(STD_INPUT_HANDLE);
    DWORD mode;
    if (GetConsoleMode(in, &mode)) return hsy_term_console_key(in, mode, timeout);
    /* A pipe: waited on by looking into it; a file is always ready. */
    if (timeout > 0.0 && GetFileType(in) == FILE_TYPE_PIPE) {
        ULONGLONG until = GetTickCount64() + (ULONGLONG)(timeout * 1000.0);
        DWORD ready = 0;
        while (PeekNamedPipe(in, NULL, 0, NULL, &ready, NULL) && ready == 0) {
            if (GetTickCount64() >= until) return -1;
            Sleep(10);
        }
    }
    uint8_t lead;
    if (!hsy_term_next_byte(&lead)) {
        if (timeout > 0.0) Sleep((DWORD)(timeout * 1000.0));
        return -1;
    }
    return hsy_term_decode(lead, hsy_term_next_byte);
}

/* Lets the console read escape sequences, `\x1b[2J` among them; once is enough. */
void hsy_term_prepare(void);
void hsy_term_prepare(void) {
    HANDLE out = GetStdHandle(STD_OUTPUT_HANDLE);
    DWORD mode;
    if (GetConsoleMode(out, &mode)) SetConsoleMode(out, mode | 0x0004);
}
#else
#include <poll.h>
#include <termios.h>
#include <time.h>
#include <unistd.h>

static int hsy_term_next_byte(uint8_t* b) {
    ssize_t got;
    do got = read(0, b, 1); while (got < 0 && errno == EINTR);
    return got == 1;
}

int32_t hsy_term_key(double timeout);
int32_t hsy_term_key(double timeout) {
    /* On a terminal, keys come one by one, unseen, and Ctrl-C as a key: the terminal is put
       back as it was before returning. */
    struct termios was;
    int terminal = isatty(0) && tcgetattr(0, &was) == 0;
    if (terminal) {
        struct termios raw = was;
        raw.c_lflag &= ~(tcflag_t)(ICANON | ECHO | ISIG);
        raw.c_cc[VMIN] = 1;
        raw.c_cc[VTIME] = 0;
        tcsetattr(0, TCSANOW, &raw);
    }
    int32_t got = -1;
    struct pollfd in = { 0, POLLIN, 0 };
    int ready;
    do ready = poll(&in, 1, timeout > 0.0 ? (int)(timeout * 1000.0) : -1); while (ready < 0 && errno == EINTR);
    if (ready > 0) {
        uint8_t lead;
        if (hsy_term_next_byte(&lead)) {
            got = hsy_term_decode(lead, hsy_term_next_byte);
            if (got == '\r') got = '\n';
        } else if (timeout > 0.0) {
            /* The input has ended: the wait is kept, so a loop asking again does not spin. */
            struct timespec wait = { (time_t)timeout, (long)((timeout - (double)(time_t)timeout) * 1e9) };
            nanosleep(&wait, NULL);
        }
    }
    if (terminal) tcsetattr(0, TCSANOW, &was);
    return got;
}

void hsy_term_prepare(void);
void hsy_term_prepare(void) {}
#endif
