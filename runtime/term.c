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
#include <signal.h>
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

/* `ask(..., hidden=True)`: a line that is not shown as it is typed, to free; NULL when the input
   has ended. When it is not a terminal, its next line. */
uint8_t* hsy_term_hidden(void);
uint8_t* hsy_term_hidden(void) {
    size_t count = 0, room = 64;
    char* line = (char*)malloc(room);
    int c = 0, asked = 0;
    fflush(stdout);
#ifdef _WIN32
    DWORD mode;
    int terminal = GetConsoleMode(GetStdHandle(STD_INPUT_HANDLE), &mode) != 0;
#else
    struct termios was;
    int terminal = isatty(0) && tcgetattr(0, &was) == 0;
    if (terminal) {
        /* Ctrl-C ends the line instead of the program, which first shows what is typed again. */
        struct termios quiet = was;
        quiet.c_lflag &= ~(tcflag_t)(ECHO | ISIG);
        quiet.c_cc[VEOL] = 3;
        tcsetattr(0, TCSAFLUSH, &quiet);
    }
#endif
    while (line) {
#ifdef _WIN32
        /* A key at a time, encoded in UTF-8. */
        if (terminal) {
            int32_t key = hsy_term_key(0);
            char bytes[4];
            int n = 0;
            if (key < 0) { c = EOF; break; }
            if (key == '\n') { c = '\n'; break; }
            if (key == 3) { asked = 1; break; }
            if (key == 8) {
                while (count > 0 && ((uint8_t)line[--count] & 0xC0) == 0x80) { }
                continue;
            }
            if (key < 0x80) bytes[n++] = (char)key;
            else if (key < 0x800) { bytes[n++] = (char)(0xC0 | key >> 6); bytes[n++] = (char)(0x80 | (key & 63)); }
            else if (key < 0x10000) { bytes[n++] = (char)(0xE0 | key >> 12); bytes[n++] = (char)(0x80 | (key >> 6 & 63)); bytes[n++] = (char)(0x80 | (key & 63)); }
            else { bytes[n++] = (char)(0xF0 | key >> 18); bytes[n++] = (char)(0x80 | (key >> 12 & 63)); bytes[n++] = (char)(0x80 | (key >> 6 & 63)); bytes[n++] = (char)(0x80 | (key & 63)); }
            if (count + 5 > room) line = (char*)realloc(line, room *= 2);
            for (int i = 0; line && i < n; i++) line[count++] = bytes[i];
            continue;
        }
#endif
        c = getc(stdin);
        if (c == EOF || c == '\n') break;
        if (terminal && c == 3) { asked = 1; break; }
        if (count + 1 == room) line = (char*)realloc(line, room *= 2);
        if (line) line[count++] = (char)c;
    }
    if (terminal) {
#ifndef _WIN32
        tcsetattr(0, TCSANOW, &was);
#endif
        fputc('\n', stdout);
        fflush(stdout);
    }
    if (!line) hsy_panic("out of memory");
    if (asked) {
#ifdef _WIN32
        exit(130);
#else
        raise(SIGINT);
#endif
    }
    if (c == EOF && count == 0) { free(line); return NULL; }
    line[count] = 0;
    return (uint8_t*)line;
}

/* `progress`: 0 when the bar need not be drawn, 1 to draw it, 2 for the last time; then `times`
   has the seconds since the first call of this bar, and those left, -1 when they cannot be told. A bar is
   another one when it has another total, or goes back. */
int32_t hsy_term_progress(uint64_t done, uint64_t total, double* times);
int32_t hsy_term_progress(uint64_t done, uint64_t total, double* times) {
    static uint64_t first, last, whole;
    static double start, drawn;
    static int32_t ended = 1;
#ifdef _WIN32
    double now = (double)GetTickCount64() / 1000.0;
#else
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    double now = (double)t.tv_sec + (double)t.tv_nsec / 1e9;
#endif
    if (total != whole || done < last || (ended && done != last)) {
        first = done;
        whole = total;
        start = now;
        drawn = 0;
        ended = 0;
    }
    last = done;
    times[0] = now - start;
    times[1] = done > first && done < total ? (now - start) / (double)(done - first) * (double)(total - done) : -1.0;
    if (ended) return 0;
    if (done >= total) { ended = 1; return 2; }
    /* Ten times a second at most: drawing would take longer than the work. */
    if (drawn != 0 && now - drawn < 0.1) return 0;
    drawn = now;
    return 1;
}
