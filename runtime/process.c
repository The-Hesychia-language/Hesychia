/* `os.run` and `os.output`: a program found on the PATH, started in a folder, its output
   taken or left where this program's goes. */
typedef struct { uint8_t* data; size_t length; size_t capacity; } hsy_process_buffer;
/* `failure`: 0 when the program ran, 1 when the folder could not be entered, 2 when the
   program could not start; `reason` says why. */
typedef struct {
    int32_t code;
    int32_t failure;
    const char* reason;
    hsy_process_buffer out;
    hsy_process_buffer err;
} hsy_process;

static void hsy_process_push(hsy_process_buffer* b, const uint8_t* data, size_t count) {
    if (b->length + count > b->capacity) {
        size_t capacity = b->capacity ? b->capacity * 2 : 4096;
        while (capacity < b->length + count) capacity *= 2;
        uint8_t* grown = (uint8_t*)realloc(b->data, capacity);
        if (!grown) hsy_panic("out of memory");
        b->data = grown;
        b->capacity = capacity;
    }
    memcpy(b->data + b->length, data, count);
    b->length += count;
}

#ifdef _WIN32
#include <windows.h>

/* One argument as the C runtime of the program started reads it back: quoted when it holds a
   space, a tab or a quote, a quote escaped, and the backslashes before a quote doubled. */
static void hsy_process_quote(hsy_process_buffer* line, const char* arg) {
    if (line->length) hsy_process_push(line, (const uint8_t*)" ", 1);
    if (*arg && !strpbrk(arg, " \t\n\v\"")) {
        hsy_process_push(line, (const uint8_t*)arg, strlen(arg));
        return;
    }
    hsy_process_push(line, (const uint8_t*)"\"", 1);
    for (const char* c = arg;; c++) {
        size_t slashes = 0;
        while (*c == '\\') { slashes++; c++; }
        size_t doubled = (*c == '"' || *c == 0) ? slashes * 2 : slashes;
        for (size_t i = 0; i < doubled; i++) hsy_process_push(line, (const uint8_t*)"\\", 1);
        if (*c == 0) break;
        if (*c == '"') hsy_process_push(line, (const uint8_t*)"\\", 1);
        hsy_process_push(line, (const uint8_t*)c, 1);
    }
    hsy_process_push(line, (const uint8_t*)"\"", 1);
}

typedef struct { HANDLE from; hsy_process_buffer* into; } hsy_process_reader;

static void hsy_process_drain(HANDLE from, hsy_process_buffer* into) {
    uint8_t chunk[65536];
    DWORD got;
    while (ReadFile(from, chunk, sizeof chunk, &got, NULL) && got > 0) hsy_process_push(into, chunk, got);
}

static DWORD WINAPI hsy_process_read_thread(LPVOID given) {
    hsy_process_reader* r = (hsy_process_reader*)given;
    hsy_process_drain(r->from, r->into);
    return 0;
}

/* Writes `input` to the program, then closes its input; a program that stops reading ends it. */
typedef struct { HANDLE to; const uint8_t* data; size_t length; } hsy_process_writer;

static DWORD WINAPI hsy_process_write_thread(LPVOID given) {
    hsy_process_writer* w = (hsy_process_writer*)given;
    size_t done = 0;
    DWORD put;
    while (done < w->length) {
        DWORD part = w->length - done > 65536 ? 65536 : (DWORD)(w->length - done);
        if (!WriteFile(w->to, w->data + done, part, &put, NULL)) break;
        done += put;
    }
    CloseHandle(w->to);
    return 0;
}

uint8_t* hsy_process_run(char** argv, const char* cwd, int32_t capture, const uint8_t* input, size_t input_length, int32_t has_input);
uint8_t* hsy_process_run(char** argv, const char* cwd, int32_t capture, const uint8_t* input, size_t input_length, int32_t has_input) {
    hsy_process* p = (hsy_process*)calloc(1, sizeof(hsy_process));
    if (!p) hsy_panic("out of memory");
    hsy_process_buffer line = {0};
    for (char** a = argv; *a; a++) hsy_process_quote(&line, *a);
    hsy_process_push(&line, (const uint8_t*)"", 1);
    SECURITY_ATTRIBUTES inherit = { sizeof(SECURITY_ATTRIBUTES), NULL, TRUE };
    HANDLE out_read = NULL, out_write = NULL, err_read = NULL, err_write = NULL, in_read = NULL, in_write = NULL;
    STARTUPINFOA start;
    memset(&start, 0, sizeof start);
    start.cb = sizeof start;
    start.dwFlags = STARTF_USESTDHANDLES;
    start.hStdInput = GetStdHandle(STD_INPUT_HANDLE);
    start.hStdOutput = GetStdHandle(STD_OUTPUT_HANDLE);
    start.hStdError = GetStdHandle(STD_ERROR_HANDLE);
    if (capture) {
        if (!CreatePipe(&out_read, &out_write, &inherit, 0) || !CreatePipe(&err_read, &err_write, &inherit, 0)) hsy_panic("a pipe to the program could not be made");
        SetHandleInformation(out_read, HANDLE_FLAG_INHERIT, 0);
        SetHandleInformation(err_read, HANDLE_FLAG_INHERIT, 0);
        start.hStdOutput = out_write;
        start.hStdError = err_write;
    }
    if (has_input) {
        if (!CreatePipe(&in_read, &in_write, &inherit, 0)) hsy_panic("a pipe to the program could not be made");
        SetHandleInformation(in_write, HANDLE_FLAG_INHERIT, 0);
        start.hStdInput = in_read;
    }
    hsy_spawn_hook* hook = hsy_next_spawn;
    hsy_next_spawn = NULL;
    STARTUPINFOEXA extended;
    memset(&extended, 0, sizeof extended);
    extended.StartupInfo = start;
    extended.StartupInfo.cb = sizeof extended;
    DWORD creation = 0;
    if (hook) {
        extended.lpAttributeList = (LPPROC_THREAD_ATTRIBUTE_LIST)hook->attributes(hook->arg);
        creation = EXTENDED_STARTUPINFO_PRESENT | CREATE_SUSPENDED;
    }
    PROCESS_INFORMATION info;
    BOOL started = CreateProcessA(NULL, (char*)line.data, NULL, NULL, TRUE, creation, NULL, cwd, hook ? &extended.StartupInfo : &start, &info);
    DWORD error = GetLastError();
    if (started && hook) {
        if (hook->started(hook->arg, info.hProcess) != 0) {
            TerminateProcess(info.hProcess, 1);
            WaitForSingleObject(info.hProcess, INFINITE);
            CloseHandle(info.hProcess);
            CloseHandle(info.hThread);
            started = FALSE;
            error = 0;
        } else {
            ResumeThread(info.hThread);
        }
    }
    free(line.data);
    if (capture) { CloseHandle(out_write); CloseHandle(err_write); }
    if (has_input) CloseHandle(in_read);
    if (!started) {
        if (capture) { CloseHandle(out_read); CloseHandle(err_read); }
        if (has_input) CloseHandle(in_write);
        /* ERROR_DIRECTORY: the folder; a missing path is the folder's when one is given and
           does not exist. */
        DWORD folder = cwd ? GetFileAttributesA(cwd) : 0;
        int folder_fault = cwd && (error == 267 || folder == INVALID_FILE_ATTRIBUTES || !(folder & FILE_ATTRIBUTE_DIRECTORY));
        p->failure = folder_fault ? 1 : 2;
        p->reason = folder_fault ? "no such folder" : (error == 2 || error == 3) ? "no such program" : error == 5 ? "permission denied" : error == 0 ? "the sandbox could not be applied" : "it could not be started";
        if (hook) hook->finished(hook->arg);
        return (uint8_t*)p;
    }
    CloseHandle(info.hThread);
    hsy_process_writer writer = { in_write, input, input_length };
    HANDLE writing = NULL;
    if (has_input) {
        writing = CreateThread(NULL, 0, hsy_process_write_thread, &writer, 0, NULL);
        if (!writing) hsy_panic("a thread could not be started");
    }
    if (capture) {
        hsy_process_reader errors = { err_read, &p->err };
        HANDLE thread = CreateThread(NULL, 0, hsy_process_read_thread, &errors, 0, NULL);
        if (!thread) hsy_panic("a thread could not be started");
        hsy_process_drain(out_read, &p->out);
        WaitForSingleObject(thread, INFINITE);
        CloseHandle(thread);
        CloseHandle(out_read);
        CloseHandle(err_read);
    }
    if (writing) {
        WaitForSingleObject(writing, INFINITE);
        CloseHandle(writing);
    }
    WaitForSingleObject(info.hProcess, INFINITE);
    DWORD code = 1;
    GetExitCodeProcess(info.hProcess, &code);
    CloseHandle(info.hProcess);
    if (hook) hook->finished(hook->arg);
    p->code = (int32_t)code;
    return (uint8_t*)p;
}
#else
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <sys/wait.h>
#include <unistd.h>
#if defined(__linux__)
#include <sys/syscall.h>
#endif

/* In the new process: every file and connection beyond the three standard streams closes when
   the program starts, whatever opened it (a C library included). */
static void hsy_process_close_others(void) {
#if defined(__linux__) && defined(SYS_close_range)
    /* CLOSE_RANGE_CLOEXEC, since Linux 5.11. */
    if (syscall(SYS_close_range, 3u, ~0u, 4u) == 0) return;
#endif
    long last = sysconf(_SC_OPEN_MAX);
    if (last < 0 || last > 65536) last = 65536;
    for (int fd = 3; fd < last; fd++) fcntl(fd, F_SETFD, FD_CLOEXEC);
}

static int hsy_process_pipe(int ends[2]) {
    if (pipe(ends) != 0) return -1;
    fcntl(ends[0], F_SETFD, FD_CLOEXEC);
    fcntl(ends[1], F_SETFD, FD_CLOEXEC);
    return 0;
}

/* `write` to the program's input, which may have ended without reading it all: that gives an
   error, and must not send this program the SIGPIPE that would end it. What a signal does is
   set for all the threads at once, so it is held back in this one instead. */
static ssize_t hsy_process_write(int fd, const uint8_t* data, size_t n) {
#ifdef F_SETNOSIGPIPE
    /* macOS: set on the pipe itself, when it is made. */
    return write(fd, data, n);
#else
    /* On Linux `sigprocmask` is for the calling thread alone, and asks for no thread library. */
    sigset_t pipe_signal, before, waiting;
    sigemptyset(&pipe_signal);
    sigaddset(&pipe_signal, SIGPIPE);
    sigpending(&waiting);
    sigprocmask(SIG_BLOCK, &pipe_signal, &before);
    ssize_t put = write(fd, data, n);
    int reason = errno;
    if (put < 0 && reason == EPIPE && !sigismember(&waiting, SIGPIPE)) {
        struct timespec now = { 0, 0 };
        while (sigtimedwait(&pipe_signal, NULL, &now) < 0 && errno == EINTR) {}
    }
    sigprocmask(SIG_SETMASK, &before, NULL);
    errno = reason;
    return put;
#endif
}

/* Writes `input` to the program's input `in` and reads its output and errors as it writes them,
   so that no pipe fills while another waits; any of the three may be -1. The input is closed
   once written, or when the program stops reading it. */
static void hsy_process_drain(int in, const uint8_t* input, size_t length, int out, int err, hsy_process* p) {
    struct pollfd ends[3] = { { out, POLLIN, 0 }, { err, POLLIN, 0 }, { in, POLLOUT, 0 } };
    hsy_process_buffer* into[2] = { &p->out, &p->err };
    int open = (out >= 0) + (err >= 0) + (in >= 0);
    size_t done = 0;
    if (in >= 0 && length == 0) { close(in); ends[2].fd = -1; open--; }
    uint8_t chunk[65536];
    while (open > 0) {
        if (poll(ends, 3, -1) < 0) {
            if (errno == EINTR) continue;
            hsy_panic("the process could not be followed to its end");
        }
        if (ends[2].fd >= 0 && ends[2].revents) {
            ssize_t put = hsy_process_write(ends[2].fd, input + done, length - done > 65536 ? 65536 : length - done);
            if (put > 0) done += (size_t)put;
            if (done == length || (put < 0 && errno != EINTR && errno != EAGAIN)) {
                close(ends[2].fd);
                ends[2].fd = -1;
                open--;
            }
        }
        for (int i = 0; i < 2; i++) {
            if (ends[i].fd < 0 || !ends[i].revents) continue;
            ssize_t got = read(ends[i].fd, chunk, sizeof chunk);
            if (got > 0) {
                hsy_process_push(into[i], chunk, (size_t)got);
            } else if (got == 0 || errno != EINTR) {
                close(ends[i].fd);
                ends[i].fd = -1;
                open--;
            }
        }
    }
}

uint8_t* hsy_process_run(char** argv, const char* cwd, int32_t capture, const uint8_t* input, size_t input_length, int32_t has_input);
uint8_t* hsy_process_run(char** argv, const char* cwd, int32_t capture, const uint8_t* input, size_t input_length, int32_t has_input) {
    hsy_process* p = (hsy_process*)calloc(1, sizeof(hsy_process));
    if (!p) hsy_panic("out of memory");
    int report[2], out[2] = { -1, -1 }, err[2] = { -1, -1 }, in[2] = { -1, -1 };
    if (hsy_process_pipe(report) != 0) hsy_panic("a pipe to the program could not be made");
    if (capture && (hsy_process_pipe(out) != 0 || hsy_process_pipe(err) != 0)) hsy_panic("a pipe to the program could not be made");
    if (has_input && hsy_process_pipe(in) != 0) hsy_panic("a pipe to the program could not be made");
    hsy_spawn_hook* hook = hsy_next_spawn;
    hsy_next_spawn = NULL;
    fflush(NULL);
    hsy_env_lock(); /* the child takes the environment as it is now */
    pid_t pid = fork();
    if (pid != 0) hsy_env_unlock();
    if (pid < 0) hsy_panic("the process could not be started");
    if (pid == 0) {
        /* The child: on a failure it writes which step failed and `errno` to `report`, which
           closes by itself once the program starts. */
        int failed[2] = { 1, 0 };
        hsy_process_close_others();
        if ((capture && (dup2(out[1], 1) < 0 || dup2(err[1], 2) < 0)) || (has_input && dup2(in[0], 0) < 0)) { failed[0] = 2; failed[1] = errno; }
        else if (cwd && chdir(cwd) != 0) failed[1] = errno;
        else if (hook && (failed[1] = hook->child(hook->arg)) != 0) failed[0] = 3;
        else { execvp(argv[0], argv); failed[0] = 2; failed[1] = errno; }
        ssize_t written = write(report[1], failed, sizeof failed);
        (void)written;
        _exit(127);
    }
    close(report[1]);
    if (capture) { close(out[1]); close(err[1]); }
    if (has_input) {
        close(in[0]);
        fcntl(in[1], F_SETFL, fcntl(in[1], F_GETFL) | O_NONBLOCK);
#ifdef F_SETNOSIGPIPE
        fcntl(in[1], F_SETNOSIGPIPE, 1);
#endif
    }
    int failed[2];
    ssize_t got;
    do got = read(report[0], failed, sizeof failed); while (got < 0 && errno == EINTR);
    close(report[0]);
    if (got == (ssize_t)sizeof failed) {
        if (capture) { close(out[0]); close(err[0]); }
        if (has_input) close(in[1]);
        while (waitpid(pid, NULL, 0) < 0 && errno == EINTR) {}
        if (hook) hook->finished(hook->arg);
        p->failure = failed[0] == 3 ? 2 : failed[0];
        p->reason = failed[0] == 1 && failed[1] == ENOENT ? "no such folder"
            : failed[0] == 2 && failed[1] == ENOENT ? "no such program"
            : failed[0] == 3 ? "the sandbox could not be applied" : strerror(failed[1]);
        return (uint8_t*)p;
    }
    if (capture || has_input) hsy_process_drain(in[1], input, input_length, out[0], err[0], p);
    int status = 0;
    while (waitpid(pid, &status, 0) < 0) {
        if (errno != EINTR) hsy_panic("the process could not be followed to its end");
    }
    p->code = WIFEXITED(status) ? WEXITSTATUS(status) : 128 + WTERMSIG(status);
    if (hook) hook->finished(hook->arg);
    return (uint8_t*)p;
}
#endif

int32_t hsy_process_code(uint8_t* p);
int32_t hsy_process_code(uint8_t* p) { return ((hsy_process*)p)->code; }
int32_t hsy_process_failure(uint8_t* p);
int32_t hsy_process_failure(uint8_t* p) { return ((hsy_process*)p)->failure; }
const uint8_t* hsy_process_reason(uint8_t* p);
const uint8_t* hsy_process_reason(uint8_t* p) { return (const uint8_t*)((hsy_process*)p)->reason; }
/* The bytes the program wrote: `which` 1 for its output, 2 for its errors. */
uint8_t* hsy_process_data(uint8_t* p, int32_t which);
uint8_t* hsy_process_data(uint8_t* p, int32_t which) {
    hsy_process* q = (hsy_process*)p;
    return which == 1 ? q->out.data : q->err.data;
}
size_t hsy_process_length(uint8_t* p, int32_t which);
size_t hsy_process_length(uint8_t* p, int32_t which) {
    hsy_process* q = (hsy_process*)p;
    return which == 1 ? q->out.length : q->err.length;
}
void hsy_process_close(uint8_t* p);
void hsy_process_close(uint8_t* p) {
    hsy_process* q = (hsy_process*)p;
    free(q->out.data);
    free(q->err.data);
    free(q);
}
