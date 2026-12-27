/* `archive`: deflate through zlib, and what an archive keeps of a file that `fs` does not say: its
   permissions, its date, the target of a link. */
#include <zlib.h>
#include <sys/stat.h>
#ifdef _WIN32
#include <sys/utime.h>
#else
#include <unistd.h>
#include <utime.h>
#endif

/* What `inflate` came to. */
enum { HSY_ZIP_GOOD = 0, HSY_ZIP_BAD = 1, HSY_ZIP_LARGE = 2, HSY_ZIP_CUT = 3 };

/* The `n` bytes at `in`, compressed: `bits` is zlib's, -15 for deflate alone, 31 for gzip. The
   result is the caller's to free; NULL when zlib fails. */
uint8_t* hsy_zip_deflate(const uint8_t* in, size_t n, int32_t bits, size_t* length);
uint8_t* hsy_zip_deflate(const uint8_t* in, size_t n, int32_t bits, size_t* length) {
    z_stream z;
    memset(&z, 0, sizeof z);
    if (deflateInit2(&z, Z_DEFAULT_COMPRESSION, Z_DEFLATED, bits, 8, Z_DEFAULT_STRATEGY) != Z_OK) return NULL;
    size_t room = n / 2 + 1024, made = 0;
    uint8_t* out = (uint8_t*)malloc(room);
    int state = Z_OK;
    z.next_in = (Bytef*)(uintptr_t)in;
    while (out && state != Z_STREAM_END) {
        if (z.avail_in == 0 && n > 0) {
            z.avail_in = n > (1u << 30) ? 1u << 30 : (uInt)n;
            n -= z.avail_in;
        }
        if (made == room) {
            uint8_t* larger = (uint8_t*)realloc(out, room * 2);
            if (!larger) { free(out); out = NULL; break; }
            out = larger;
            room *= 2;
        }
        size_t left = room - made;
        z.next_out = out + made;
        z.avail_out = left > (1u << 30) ? 1u << 30 : (uInt)left;
        uInt before = z.avail_out;
        state = deflate(&z, n > 0 ? Z_NO_FLUSH : Z_FINISH);
        made += before - z.avail_out;
        if (state == Z_STREAM_ERROR) { free(out); out = NULL; }
    }
    deflateEnd(&z);
    *length = made;
    return out;
}

/* The reverse, of `limit` bytes at most. With `bits` 47, gzip or zlib, several gzip streams one after
   the other giving one text, as gzip has it, and zeros after them being nothing. */
uint8_t* hsy_zip_inflate(const uint8_t* in, size_t n, int32_t bits, size_t limit, size_t* length, int32_t* state_out);
uint8_t* hsy_zip_inflate(const uint8_t* in, size_t n, int32_t bits, size_t limit, size_t* length, int32_t* state_out) {
    z_stream z;
    memset(&z, 0, sizeof z);
    *state_out = HSY_ZIP_BAD;
    *length = 0;
    if (inflateInit2(&z, bits) != Z_OK) return NULL;
    /* One byte past the limit tells that there is more. */
    size_t most = limit == SIZE_MAX ? limit : limit + 1;
    size_t room = n < SIZE_MAX / 4 ? n * 4 + 1024 : n, made = 0;
    if (room > most) room = most;
    uint8_t* out = (uint8_t*)malloc(room);
    if (!out) hsy_panic("out of memory");
    z.next_in = (Bytef*)(uintptr_t)in;
    for (;;) {
        if (z.avail_in == 0 && n > 0) {
            z.avail_in = n > (1u << 30) ? 1u << 30 : (uInt)n;
            n -= z.avail_in;
        }
        if (made == room) {
            if (made > limit) { *state_out = HSY_ZIP_LARGE; break; }
            room = room > most / 2 ? most : room * 2;
            uint8_t* larger = (uint8_t*)realloc(out, room);
            if (!larger) hsy_panic("out of memory");
            out = larger;
        }
        size_t left = room - made;
        z.next_out = out + made;
        z.avail_out = left > (1u << 30) ? 1u << 30 : (uInt)left;
        uInt before = z.avail_out;
        int state = inflate(&z, Z_NO_FLUSH);
        made += before - z.avail_out;
        if (state == Z_STREAM_END) {
            size_t rest = n + z.avail_in;
            if (bits > 15 && rest >= 2 && z.next_in[0] == 0x1f && z.next_in[1] == 0x8b) {
                if (inflateReset(&z) != Z_OK) break;
                continue;
            }
            while (bits > 15 && rest > 0 && *z.next_in == 0) { z.next_in++; rest--; }
            *state_out = made > limit ? HSY_ZIP_LARGE : rest > 0 && bits > 15 ? HSY_ZIP_BAD : HSY_ZIP_GOOD;
            break;
        }
        if (state == Z_BUF_ERROR || state == Z_OK) {
            if (z.avail_in == 0 && n == 0 && z.avail_out > 0) { *state_out = HSY_ZIP_CUT; break; }
            continue;
        }
        break;
    }
    inflateEnd(&z);
    if (*state_out != HSY_ZIP_GOOD) { free(out); return NULL; }
    *length = made;
    return out;
}

uint32_t hsy_zip_crc(const uint8_t* data, size_t n);
uint32_t hsy_zip_crc(const uint8_t* data, size_t n) {
    uLong crc = crc32(0, NULL, 0);
    while (n > 0) {
        uInt part = n > (1u << 30) ? 1u << 30 : (uInt)n;
        crc = crc32(crc, data, part);
        data += part;
        n -= part;
    }
    return (uint32_t)crc;
}

/* What the thing at `path` is, a link itself and not its target: 0 for a file, 1 a folder, 2 a
   link, 3 for the rest (a device, a pipe), -1 when it cannot be read. Its permissions go to `mode`. */
int32_t hsy_zip_look(const char* path, uint32_t* mode);
int32_t hsy_zip_look(const char* path, uint32_t* mode) {
    struct stat st;
#ifdef _WIN32
    if (stat(path, &st) != 0) return -1;
#else
    if (lstat(path, &st) != 0) return -1;
    if (S_ISLNK(st.st_mode)) { *mode = 0777; return 2; }
#endif
    *mode = (uint32_t)st.st_mode & 0777;
    return S_ISREG(st.st_mode) ? 0 : S_ISDIR(st.st_mode) ? 1 : 3;
}

/* Whether two paths lead to one file. */
int32_t hsy_zip_same(const char* a, const char* b);
int32_t hsy_zip_same(const char* a, const char* b) {
#ifdef _WIN32
    char x[_MAX_PATH], y[_MAX_PATH];
    return _fullpath(x, a, sizeof x) && _fullpath(y, b, sizeof y) && _stricmp(x, y) == 0;
#else
    struct stat x, y;
    return stat(a, &x) == 0 && stat(b, &y) == 0 && x.st_dev == y.st_dev && x.st_ino == y.st_ino;
#endif
}

/* Where the link at `path` leads, the caller's to free; NULL when it cannot be read. */
char* hsy_zip_target(const char* path);
char* hsy_zip_target(const char* path) {
#ifdef _WIN32
    (void)path;
    return NULL;
#else
    char text[4096];
    ssize_t n = readlink(path, text, sizeof text - 1);
    if (n < 0) return NULL;
    text[n] = 0;
    return strdup(text);
#endif
}

/* Makes a link at `path`, which must be free. */
int32_t hsy_zip_link(const char* target, const char* path);
int32_t hsy_zip_link(const char* target, const char* path) {
#ifdef _WIN32
    (void)target;
    (void)path;
    return -1;
#else
    return symlink(target, path);
#endif
}

/* Gives a file or a folder just made its permissions and its date, as well as the system can. */
void hsy_zip_finish(const char* path, uint32_t mode, double modified);
void hsy_zip_finish(const char* path, uint32_t mode, double modified) {
#ifdef _WIN32
    struct _utimbuf when = { (time_t)modified, (time_t)modified };
    (void)mode;
    _utime(path, &when);
#else
    struct utimbuf when = { (time_t)modified, (time_t)modified };
    int done = chmod(path, (mode_t)mode);
    done |= utime(path, &when);
    (void)done;
#endif
}
