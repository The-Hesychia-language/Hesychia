HSY_UNUSED static void hsy_str_drop(hsy_str* s) {
    if (s->cap) free(s->data);
    *s = (hsy_str){0};
}

HSY_UNUSED static void hsy_str_append(hsy_str* s, const char* p, size_t n) {
    size_t need = s->len + n + 1;
    if (s->cap < need) {
        size_t cap = s->cap ? s->cap : 16;
        while (cap < need) cap *= 2;
        /* `s += s` adds the very text that growing moves: it is found again where it went. */
        size_t at = (size_t)((uintptr_t)p - (uintptr_t)s->data);
        bool itself = s->cap && at < s->cap;
        char* data = s->cap ? hsy_realloc(s->data, cap) : hsy_alloc(cap);
        if (!s->cap && s->len) memcpy(data, s->data, s->len);
        s->data = data;
        s->cap = cap;
        if (itself) p = data + at;
    }
    if (n) memcpy(s->data + s->len, p, n);
    s->len += n;
    s->data[s->len] = 0;
}

HSY_UNUSED static void hsy_str_push_str(hsy_str* s, const hsy_str* t) {
    hsy_str_append(s, t->data, t->len);
}

HSY_UNUSED static hsy_str hsy_str_concat(const hsy_str* a, const hsy_str* b) {
    hsy_str r = {0};
    hsy_str_append(&r, a->data, a->len);
    hsy_str_append(&r, b->data, b->len);
    return r;
}

HSY_UNUSED static hsy_str hsy_str_copy(const hsy_str* s) {
    if (!s->cap) return *s;
    hsy_str r = {0};
    hsy_str_append(&r, s->data, s->len);
    return r;
}

HSY_UNUSED static bool hsy_str_eq(const hsy_str* a, const hsy_str* b) {
    return a->len == b->len && (a->len == 0 || memcmp(a->data, b->data, a->len) == 0);
}

/* Characters are counted as code points: every byte that does not continue a UTF-8 sequence. */
HSY_UNUSED static size_t hsy_str_chars(const hsy_str* s) {
    size_t n = 0;
    for (size_t i = 0; i < s->len; i++) n += ((unsigned char)s->data[i] & 0xC0) != 0x80;
    return n;
}

/* The code point that starts at byte `*at` of a text, which is valid UTF-8; `*at` moves past it. */
HSY_UNUSED static uint32_t hsy_str_next_char(const hsy_str* s, size_t* at) {
    const unsigned char* p = (const unsigned char*)s->data + *at;
    uint32_t c = p[0];
    size_t n = 1;
    if (c >= 0xF0) { c &= 0x07; n = 4; }
    else if (c >= 0xE0) { c &= 0x0F; n = 3; }
    else if (c >= 0xC0) { c &= 0x1F; n = 2; }
    if (n > s->len - *at) n = s->len - *at;
    for (size_t i = 1; i < n; i++) c = (c << 6) | (p[i] & 0x3F);
    *at += n;
    return c;
}

/* Byte order, which is also the order of code points in UTF-8. */
HSY_UNUSED static int hsy_str_cmp(const hsy_str* a, const hsy_str* b) {
    size_t n = a->len < b->len ? a->len : b->len;
    int c = n ? memcmp(a->data, b->data, n) : 0;
    return c ? c : (a->len > b->len) - (a->len < b->len);
}

HSY_UNUSED static uint8_t hsy_str_byte(const hsy_str* s, size_t i) {
    if (i >= s->len) hsy_out_of_range(i, s->len);
    return (uint8_t)s->data[i];
}

/* The text of valid UTF-8 bytes (shortest forms, no surrogates, at most U+10FFFF); `*ok` says
   whether they were, and the text is empty when not. */
HSY_UNUSED static hsy_str hsy_str_from_bytes(const char* p, size_t n, bool* ok) {
    const uint8_t* b = (const uint8_t*)p;
    hsy_str r = {0};
    *ok = false;
    for (size_t i = 0; i < n;) {
        uint8_t c = b[i];
        size_t extra = c < 0x80 ? 0 : c >= 0xC2 && c < 0xE0 ? 1 : c >= 0xE0 && c < 0xF0 ? 2 : c >= 0xF0 && c < 0xF5 ? 3 : 4;
        if (extra == 4 || (extra > 0 && i + extra >= n)) return r;
        for (size_t k = 1; k <= extra; k++) if ((b[i + k] & 0xC0) != 0x80) return r;
        if ((c == 0xE0 && b[i + 1] < 0xA0) || (c == 0xED && b[i + 1] >= 0xA0)) return r;
        if ((c == 0xF0 && b[i + 1] < 0x90) || (c == 0xF4 && b[i + 1] >= 0x90)) return r;
        i += extra + 1;
    }
    *ok = true;
    hsy_str_append(&r, p, n);
    return r;
}

HSY_UNUSED static size_t hsy_str_bytes(const hsy_str* s) {
    return s->len;
}

HSY_UNUSED static uint8_t* hsy_str_c(const hsy_str* s) {
    return (uint8_t*)(s->data ? s->data : "");
}

HSY_UNUSED static hsy_str hsy_str_from_c(const uint8_t* p) {
    const char* text = (const char*)p;
    size_t n = strlen(text);
    bool ok;
    hsy_str r = hsy_str_from_bytes(text, n, &ok);
    if (ok) return r;
    /* Not UTF-8, as a file's name or an argument may be: each byte that is not part of a
       character becomes U+FFFD, as `str.from_any_bytes` does. */
    for (size_t i = 0; i < n;) {
        size_t length = 1;
        while (length < 4 && i + length < n && ((unsigned char)text[i + length] & 0xC0) == 0x80) length++;
        for (; length > 0; length--) {
            hsy_str one = hsy_str_from_bytes(text + i, length, &ok);
            hsy_str_drop(&one);
            if (ok) break;
        }
        if (length) hsy_str_append(&r, text + i, length);
        else hsy_str_append(&r, "\xEF\xBF\xBD", 3);
        i += length ? length : 1;
    }
    return r;
}

HSY_UNUSED static void hsy_str_push_uint(hsy_str* s, unsigned __int128 v) {
    char buf[40];
    size_t i = sizeof buf;
    do buf[--i] = (char)('0' + (int)(v % 10)); while ((v /= 10) != 0);
    hsy_str_append(s, buf + i, sizeof buf - i);
}

HSY_UNUSED static void hsy_str_push_int(hsy_str* s, __int128 v) {
    if (v < 0) hsy_str_append(s, "-", 1);
    hsy_str_push_uint(s, v < 0 ? -(unsigned __int128)v : (unsigned __int128)v);
}

/* The shortest text that reads back as the same number, with `.0` for whole values. */
/* Like Python: the fewest digits that read back as the same value (as a `float` when
   `single`), in plain notation for exponents from -4 to 15, in scientific notation otherwise. */
HSY_UNUSED static void hsy_str_push_float_as(hsy_str* s, double v, bool single) {
    char buf[64];
    int n = 0, digits = 1;
    if (v != v) {
        /* Without the sign some processors give it. */
        hsy_str_append(s, "nan", 3);
        return;
    }
    if (v - v != 0) {
        n = snprintf(buf, sizeof buf, "%g", v);
        hsy_str_append(s, buf, (size_t)n);
        return;
    }
    for (; digits <= 17; digits++) {
        snprintf(buf, sizeof buf, "%.*e", digits - 1, v);
        double back = strtod(buf, NULL);
        if (single ? (float)back == (float)v : back == v) break;
    }
    int exponent = atoi(strchr(buf, 'e') + 1);
    if (exponent >= -4 && exponent < 16) {
        int decimals = digits - 1 - exponent;
        n = snprintf(buf, sizeof buf, "%.*f", decimals > 0 ? decimals : 0, v);
        hsy_str_append(s, buf, (size_t)n);
        if (!strchr(buf, '.')) hsy_str_append(s, ".0", 2);
        return;
    }
    n = snprintf(buf, sizeof buf, "%.*e", digits - 1, v);
    char* e = strchr(buf, 'e');
    /* `1e+16`, not `1e+016`: the exponent without leading zeros, as Python writes it. */
    char sign = e[1];
    int value = abs(atoi(e + 1));
    n = (int)(e - buf);
    n += snprintf(e, sizeof buf - (size_t)n, "e%c%02d", sign, value);
    hsy_str_append(s, buf, (size_t)n);
}

HSY_UNUSED static void hsy_str_push_float(hsy_str* s, double v) { hsy_str_push_float_as(s, v, false); }
HSY_UNUSED static void hsy_str_push_float32(hsy_str* s, float v) { hsy_str_push_float_as(s, v, true); }

HSY_UNUSED static void hsy_str_push_bool(hsy_str* s, bool v) {
    if (v) hsy_str_append(s, "True", 4); else hsy_str_append(s, "False", 5);
}

HSY_UNUSED static void hsy_str_push_char(hsy_str* s, uint32_t c) {
    char b[4];
    size_t n;
    if (c < 0x80) { b[0] = (char)c; n = 1; }
    else if (c < 0x800) { b[0] = (char)(0xC0 | (c >> 6)); b[1] = (char)(0x80 | (c & 0x3F)); n = 2; }
    else if (c < 0x10000) {
        b[0] = (char)(0xE0 | (c >> 12)); b[1] = (char)(0x80 | ((c >> 6) & 0x3F));
        b[2] = (char)(0x80 | (c & 0x3F)); n = 3;
    } else {
        b[0] = (char)(0xF0 | (c >> 18)); b[1] = (char)(0x80 | ((c >> 12) & 0x3F));
        b[2] = (char)(0x80 | ((c >> 6) & 0x3F)); b[3] = (char)(0x80 | (c & 0x3F)); n = 4;
    }
    hsy_str_append(s, b, n);
}

/* A text inside a list or a struct, as Python writes it: between single quotes, or double ones when it
   holds single ones only; what would end it or break the line is escaped. */
void hsy_str_push_quoted(hsy_str* out, const hsy_str* t);
void hsy_str_push_quoted(hsy_str* out, const hsy_str* t) {
    static const char digits[] = "0123456789abcdef";
    bool single = t->len && memchr(t->data, '\'', t->len);
    char quote = single && !memchr(t->data, '"', t->len) ? '"' : '\'';
    hsy_str_append(out, &quote, 1);
    size_t kept = 0;
    for (size_t i = 0; i < t->len; i++) {
        unsigned char c = (unsigned char)t->data[i];
        if (c >= 32 && c != 127 && c != '\\' && c != (unsigned char)quote) continue;
        if (i > kept) hsy_str_append(out, t->data + kept, i - kept);
        kept = i + 1;
        char escape[4] = { '\\', (char)c, 0, 0 };
        size_t n = 2;
        if (c == '\n') escape[1] = 'n';
        else if (c == '\r') escape[1] = 'r';
        else if (c == '\t') escape[1] = 't';
        else if (c < 32 || c == 127) { escape[1] = 'x'; escape[2] = digits[c >> 4]; escape[3] = digits[c & 15]; n = 4; }
        hsy_str_append(out, escape, n);
    }
    if (t->len > kept) hsy_str_append(out, t->data + kept, t->len - kept);
    hsy_str_append(out, &quote, 1);
}

__attribute__((noreturn)) HSY_UNUSED static void hsy_panic_text(const hsy_str* s) {
#ifdef HSY_PANIC_HANDLER
    HSY_PANIC_HANDLER((hsy_str*)s);
    fflush(stdout);
    __builtin_trap();
#endif
    fflush(stdout);
    fputs("panic: ", stderr);
    fwrite(s->data ? s->data : "", 1, s->len, stderr);
    fputc('\n', stderr);
    hsy_where();
    __builtin_trap();
}

int hsy_conn_write(uint8_t* conn, const uint8_t* data, size_t n);

/* `connection`: the stream is a network connection of `net`, written without a buffer. */
HSY_UNUSED static void hsy_print(const hsy_str* s, const hsy_str* end, void* stream, bool connection) {
    if (connection) {
        if (s->len) hsy_conn_write(stream, (const uint8_t*)s->data, s->len);
        if (end->len) hsy_conn_write(stream, (const uint8_t*)end->data, end->len);
        return;
    }
    fwrite(s->data ? s->data : "", 1, s->len, (FILE*)stream);
    fwrite(end->data ? end->data : "", 1, end->len, (FILE*)stream);
}


/* `Secret[str]`: the text's own buffer overwritten with zeros, then released; a literal (no
   buffer of its own) has nothing to overwrite. */
void hsy_str_wipe(hsy_str* s);
void hsy_str_wipe(hsy_str* s) {
    if (s->cap) hsy_wipe((uint8_t*)s->data, s->cap);
}

/* `Secret[str]`'s `==`: lengths first, then the bytes in constant time. */
bool hsy_str_same(const hsy_str* a, const hsy_str* b);
bool hsy_str_same(const hsy_str* a, const hsy_str* b) {
    return a->len == b->len && (a->len == 0 || hsy_same_bytes((const uint8_t*)a->data, (const uint8_t*)b->data, a->len));
}
