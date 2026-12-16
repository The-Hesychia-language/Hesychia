/* `fs.map`: a file's bytes mapped into memory. The mapping is private and copy-on-write, so
   the program may write to it and the file never changes. */
#ifdef _WIN32
#include <windows.h>
#else
#include <fcntl.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>
#endif
typedef struct { uint8_t* at; size_t length; } hsy_map;
/* The mapping of the file at `path`, or NULL with `errno` set; an empty file maps to no bytes. */
uint8_t* hsy_map_open(const char* path);
uint8_t* hsy_map_open(const char* path) {
    hsy_map* m = (hsy_map*)calloc(1, sizeof(hsy_map));
    if (!m) hsy_panic();
#ifdef _WIN32
    HANDLE file = CreateFileA(path, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
    if (file == INVALID_HANDLE_VALUE) { errno = GetLastError() == 5 ? EACCES : ENOENT; free(m); return NULL; }
    LARGE_INTEGER length;
    if (!GetFileSizeEx(file, &length)) { CloseHandle(file); errno = EIO; free(m); return NULL; }
    m->length = (size_t)length.QuadPart;
    if (m->length > 0) {
        HANDLE mapping = CreateFileMappingA(file, NULL, PAGE_WRITECOPY, 0, 0, NULL);
        if (mapping) {
            m->at = (uint8_t*)MapViewOfFile(mapping, FILE_MAP_COPY, 0, 0, 0);
            CloseHandle(mapping);
        }
        if (!m->at) { CloseHandle(file); errno = EIO; free(m); return NULL; }
    }
    CloseHandle(file);
#else
    int fd = open(path, O_RDONLY);
    if (fd < 0) { free(m); return NULL; }
    struct stat st;
    if (fstat(fd, &st) != 0) { close(fd); free(m); return NULL; }
    if (!S_ISREG(st.st_mode)) { close(fd); errno = EISDIR; free(m); return NULL; }
    m->length = (size_t)st.st_size;
    if (m->length > 0) {
        void* at = mmap(NULL, m->length, PROT_READ | PROT_WRITE, MAP_PRIVATE, fd, 0);
        if (at == MAP_FAILED) { close(fd); free(m); return NULL; }
        m->at = (uint8_t*)at;
    }
    close(fd);
#endif
    return (uint8_t*)m;
}
uint8_t* hsy_map_data(uint8_t* map);
uint8_t* hsy_map_data(uint8_t* map) { return ((hsy_map*)map)->at; }
size_t hsy_map_length(uint8_t* map);
size_t hsy_map_length(uint8_t* map) { return ((hsy_map*)map)->length; }
void hsy_map_close(uint8_t* map);
void hsy_map_close(uint8_t* map) {
    hsy_map* m = (hsy_map*)map;
#ifdef _WIN32
    if (m->at) UnmapViewOfFile(m->at);
#else
    if (m->at) munmap(m->at, m->length);
#endif
    free(m);
}
