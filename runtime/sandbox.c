/* `defsec.sandbox`: a program taking away its own rights, for good. `read` and `write` are paths
   joined by newlines. The result is a mask of what could not be applied (1 files, 2 network,
   4 programs) when `best_effort` allows it, or -1 with a reason. Nothing is applied when an
   error is reported without `best_effort`: support is checked first. */

static _Thread_local char hsy_sandbox_text[512];

const char* hsy_sandbox_reason(void);
const char* hsy_sandbox_reason(void) { return hsy_sandbox_text; }

#if defined(__linux__)
#include <fcntl.h>
#include <unistd.h>
#include <sys/prctl.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/socket.h>
#include <linux/landlock.h>
#include <linux/seccomp.h>
#include <linux/filter.h>
#include <stddef.h>
#include <linux/audit.h>
#include <signal.h>
#include <stdatomic.h>
#include <time.h>
#include <dirent.h>
#ifndef O_PATH
#define O_PATH 010000000
#endif

#if defined(__x86_64__)
#define HSY_SANDBOX_ARCH AUDIT_ARCH_X86_64
#elif defined(__aarch64__)
#define HSY_SANDBOX_ARCH AUDIT_ARCH_AARCH64
#elif defined(__riscv) && __riscv_xlen == 64
#define HSY_SANDBOX_ARCH AUDIT_ARCH_RISCV64
#endif

/* The file system rights a Landlock ABI version knows. */
static uint64_t hsy_sandbox_fs_rights(long abi) {
    uint64_t all = LANDLOCK_ACCESS_FS_EXECUTE | LANDLOCK_ACCESS_FS_WRITE_FILE | LANDLOCK_ACCESS_FS_READ_FILE |
        LANDLOCK_ACCESS_FS_READ_DIR | LANDLOCK_ACCESS_FS_REMOVE_DIR | LANDLOCK_ACCESS_FS_REMOVE_FILE |
        LANDLOCK_ACCESS_FS_MAKE_CHAR | LANDLOCK_ACCESS_FS_MAKE_DIR | LANDLOCK_ACCESS_FS_MAKE_REG |
        LANDLOCK_ACCESS_FS_MAKE_SOCK | LANDLOCK_ACCESS_FS_MAKE_FIFO | LANDLOCK_ACCESS_FS_MAKE_BLOCK |
        LANDLOCK_ACCESS_FS_MAKE_SYM;
    if (abi >= 2) all |= (1ULL << 13); /* REFER */
    if (abi >= 3) all |= (1ULL << 14); /* TRUNCATE */
    if (abi >= 5) all |= (1ULL << 15); /* IOCTL_DEV */
    return all;
}

/* The rights that apply to a file rather than a folder. */
static uint64_t hsy_sandbox_file_only(uint64_t rights) {
    return rights & (LANDLOCK_ACCESS_FS_EXECUTE | LANDLOCK_ACCESS_FS_WRITE_FILE | LANDLOCK_ACCESS_FS_READ_FILE | (1ULL << 14) | (1ULL << 15));
}

/* Gives `rights` under each path of `paths` in the ruleset `fd`; -1 with a reason. */
static int hsy_sandbox_allow(int fd, const char* paths, uint64_t rights, int optional) {
    const char* p = paths;
    while (*p) {
        const char* end = strchr(p, '\n');
        size_t n = end ? (size_t)(end - p) : strlen(p);
        char path[4096];
        if (n >= sizeof path) {
            snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "a path is too long");
            return -1;
        }
        memcpy(path, p, n);
        path[n] = 0;
        int target = open(path, O_PATH | O_CLOEXEC);
        if (target < 0 && optional && errno == ENOENT) {
            p += n;
            if (*p == '\n') p++;
            continue;
        }
        if (target < 0) {
            snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "%.400s: %.80s", path, strerror(errno));
            return -1;
        }
        struct stat st;
        uint64_t given = rights;
        if (fstat(target, &st) == 0 && !S_ISDIR(st.st_mode)) given = hsy_sandbox_file_only(rights);
        struct landlock_path_beneath_attr rule = { .allowed_access = given, .parent_fd = target };
        long done = syscall(SYS_landlock_add_rule, fd, LANDLOCK_RULE_PATH_BENEATH, &rule, 0);
        close(target);
        if (done != 0) {
            snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "%.400s: %.80s", path, strerror(errno));
            return -1;
        }
        p += n;
        if (*p == '\n') p++;
    }
    return 0;
}

/* The folders a dynamically linked program reads to start; with `run`, the programs it may start
   from them. `/dev/null` and the random devices come with them. */
static const char hsy_sandbox_system[] = "/usr\n/lib\n/lib64\n/lib32\n/etc/ld.so.cache\n/etc/ld.so.conf\n/etc/ld.so.conf.d";

/* The ruleset of these rights, ready to apply; -1 with a reason. */
static int hsy_sandbox_ruleset(const char* read, const char* write, const char* exec, int system, int run, long abi) {
    uint64_t all = hsy_sandbox_fs_rights(abi);
    struct landlock_ruleset_attr attr = { .handled_access_fs = all };
    int fd = (int)syscall(SYS_landlock_create_ruleset, &attr, sizeof attr, 0);
    if (fd < 0) {
        snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "Landlock: %s", strerror(errno));
        return -1;
    }
    uint64_t reading = LANDLOCK_ACCESS_FS_READ_FILE | LANDLOCK_ACCESS_FS_READ_DIR;
    if (run) reading |= LANDLOCK_ACCESS_FS_EXECUTE;
    uint64_t writing = run ? all : all & ~(uint64_t)LANDLOCK_ACCESS_FS_EXECUTE;
    uint64_t starting = LANDLOCK_ACCESS_FS_READ_FILE | LANDLOCK_ACCESS_FS_EXECUTE;
    int failed = hsy_sandbox_allow(fd, read, reading, 0) != 0 || hsy_sandbox_allow(fd, write, writing, 0) != 0 ||
        hsy_sandbox_allow(fd, exec, starting, 0) != 0 ||
        (system && (hsy_sandbox_allow(fd, hsy_sandbox_system, reading, 1) != 0 ||
            hsy_sandbox_allow(fd, "/dev/zero\n/dev/urandom\n/dev/random", LANDLOCK_ACCESS_FS_READ_FILE, 1) != 0 ||
            hsy_sandbox_allow(fd, "/dev/null", LANDLOCK_ACCESS_FS_READ_FILE | LANDLOCK_ACCESS_FS_WRITE_FILE, 1) != 0));
    if (failed) {
        close(fd);
        return -1;
    }
    return fd;
}

static int hsy_sandbox_files(const char* read, const char* write, const char* exec, int system, int run, long abi) {
    int fd = hsy_sandbox_ruleset(read, write, exec, system, run, abi);
    if (fd < 0) return -1;
    long done = syscall(SYS_landlock_restrict_self, fd, 0);
    if (done != 0) snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "Landlock: %s", strerror(errno));
    close(fd);
    return done == 0 ? 0 : -1;
}

/* Landlock restricts one thread, and those it starts later. The threads already there (those of
   `parallel for`, of `spawn`, of a library) are each sent a signal whose handler applies the
   ruleset, as the C library does for `setuid`; a new look at the list then finds the threads
   they started meanwhile. */
static int hsy_sandbox_shared_fd = -1;
static _Atomic int hsy_sandbox_answers, hsy_sandbox_refusals;

static void hsy_sandbox_on_signal(int number) {
    (void)number;
    int before = errno;
    if (prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0 || syscall(SYS_landlock_restrict_self, hsy_sandbox_shared_fd, 0) != 0)
        atomic_fetch_add(&hsy_sandbox_refusals, 1);
    atomic_fetch_add(&hsy_sandbox_answers, 1);
    errno = before;
}

/* The other threads of the program, in `out`; their number, or -1 with a reason. */
static int hsy_sandbox_threads(pid_t** out) {
    *out = NULL;
    DIR* tasks = opendir("/proc/self/task");
    if (!tasks) {
        snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "the program's threads cannot be listed (/proc): %s", strerror(errno));
        return -1;
    }
    pid_t self = (pid_t)syscall(SYS_gettid);
    int count = 0;
    struct dirent* entry;
    while ((entry = readdir(tasks))) {
        pid_t id = (pid_t)atoi(entry->d_name);
        if (id <= 0 || id == self) continue;
        pid_t* grown = realloc(*out, (size_t)(count + 1) * sizeof **out);
        if (!grown) hsy_panic("out of memory");
        *out = grown;
        grown[count++] = id;
    }
    closedir(tasks);
    return count;
}

/* Whether thread `id` lets signal `number` in. */
static int hsy_sandbox_listens(pid_t id, int number) {
    char path[64], text[256];
    snprintf(path, sizeof path, "/proc/self/task/%d/status", (int)id);
    FILE* f = fopen(path, "re");
    if (!f) return 1; /* It has ended. */
    unsigned long long blocked = 0;
    while (fgets(text, sizeof text, f))
        if (sscanf(text, "SigBlk: %llx", &blocked) == 1) break;
    fclose(f);
    return !((blocked >> (number - 1)) & 1);
}

/* Applies the ruleset `fd` to every other thread; -1 with a reason. */
static int hsy_sandbox_others(int fd) {
    int number = SIGRTMIN + 5;
    pid_t* ids;
    int count = hsy_sandbox_threads(&ids);
    if (count <= 0) {
        free(ids);
        return count;
    }
    for (int i = 0; i < count; i++) {
        /* A thread being started blocks signals for a moment. */
        int waits = 0;
        while (!hsy_sandbox_listens(ids[i], number) && ++waits <= 1000) {
            struct timespec pause = { 0, 1000000 };
            nanosleep(&pause, NULL);
        }
        if (waits > 1000) {
            snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "a thread of the program blocks signals and cannot be restricted: call `restrict` before it starts");
            free(ids);
            return -1;
        }
    }
    struct sigaction ours, before;
    memset(&ours, 0, sizeof ours);
    ours.sa_handler = hsy_sandbox_on_signal;
    ours.sa_flags = SA_RESTART;
    sigfillset(&ours.sa_mask);
    if (sigaction(number, &ours, &before) != 0) {
        snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "the program's threads cannot be reached: %s", strerror(errno));
        free(ids);
        return -1;
    }
    hsy_sandbox_shared_fd = fd;
    atomic_store(&hsy_sandbox_refusals, 0);
    pid_t* done = NULL;
    int finished = 0, failed = 0, fresh = 1;
    while (fresh && !failed) {
        fresh = 0;
        for (int i = 0; i < count && !failed; i++) {
            int known = 0;
            for (int k = 0; k < finished; k++) known |= done[k] == ids[i];
            if (known) continue;
            pid_t* grown = realloc(done, (size_t)(finished + 1) * sizeof *done);
            if (!grown) hsy_panic("out of memory");
            done = grown;
            done[finished++] = ids[i];
            fresh = 1;
            int answers = atomic_load(&hsy_sandbox_answers);
            if (syscall(SYS_tgkill, getpid(), ids[i], number) != 0) continue; /* It has ended. */
            int waits = 0;
            while (atomic_load(&hsy_sandbox_answers) == answers) {
                struct timespec pause = { 0, 100000 };
                nanosleep(&pause, NULL);
                if (syscall(SYS_tgkill, getpid(), ids[i], 0) != 0) break;
                if (++waits > 50000) {
                    failed = 1;
                    break;
                }
            }
        }
        if (failed) break;
        free(ids);
        count = hsy_sandbox_threads(&ids);
        if (count < 0) {
            failed = 1;
            break;
        }
    }
    if (failed || atomic_load(&hsy_sandbox_refusals)) {
        snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "a thread of the program could not be restricted");
        failed = 1;
    } else {
        sigaction(number, &before, NULL);
    }
    free(ids);
    free(done);
    return failed ? -1 : 0;
}

/* A seccomp filter: `execve` refused unless `run`; sockets of the Internet and io_uring (which
   opens them too) unless `net`; system calls of another architecture refused. */
static int hsy_sandbox_calls(int net, int run) {
#ifdef HSY_SANDBOX_ARCH
    struct sock_filter code[32];
    unsigned n = 0;
#define HSY_OP(c, k) (code[n++] = (struct sock_filter)BPF_STMT(c, k))
#define HSY_JUMP(c, k, t, f) (code[n++] = (struct sock_filter)BPF_JUMP(c, k, t, f))
    HSY_OP(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, arch));
    HSY_JUMP(BPF_JMP | BPF_JEQ | BPF_K, HSY_SANDBOX_ARCH, 1, 0);
    HSY_OP(BPF_RET | BPF_K, SECCOMP_RET_ERRNO | EPERM);
    HSY_OP(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, nr));
#if defined(__x86_64__)
    /* The x32 system calls, numbered from 0x40000000. */
    HSY_JUMP(BPF_JMP | BPF_JGE | BPF_K, 0x40000000, 0, 1);
    HSY_OP(BPF_RET | BPF_K, SECCOMP_RET_ERRNO | EPERM);
#endif
    if (!run) {
        HSY_JUMP(BPF_JMP | BPF_JEQ | BPF_K, SYS_execve, 0, 1);
        HSY_OP(BPF_RET | BPF_K, SECCOMP_RET_ERRNO | EPERM);
        HSY_JUMP(BPF_JMP | BPF_JEQ | BPF_K, SYS_execveat, 0, 1);
        HSY_OP(BPF_RET | BPF_K, SECCOMP_RET_ERRNO | EPERM);
    }
    if (!net) {
        HSY_JUMP(BPF_JMP | BPF_JEQ | BPF_K, SYS_io_uring_setup, 0, 1);
        HSY_OP(BPF_RET | BPF_K, SECCOMP_RET_ERRNO | EPERM);
        HSY_JUMP(BPF_JMP | BPF_JEQ | BPF_K, SYS_socket, 0, 4);
        HSY_OP(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, args[0]));
        HSY_JUMP(BPF_JMP | BPF_JEQ | BPF_K, AF_INET, 1, 0);
        HSY_JUMP(BPF_JMP | BPF_JEQ | BPF_K, AF_INET6, 0, 1);
        HSY_OP(BPF_RET | BPF_K, SECCOMP_RET_ERRNO | EACCES);
    }
    HSY_OP(BPF_RET | BPF_K, SECCOMP_RET_ALLOW);
#undef HSY_OP
#undef HSY_JUMP
    struct sock_fprog program = { .len = (unsigned short)n, .filter = code };
    /* SECCOMP_FILTER_FLAG_TSYNC: every thread of the program at once, or none. */
    long done = syscall(SYS_seccomp, SECCOMP_SET_MODE_FILTER, 1u, &program);
    if (done != 0) {
        snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "seccomp: %s", done > 0 ? "a thread has a filter of its own" : strerror(errno));
        return -1;
    }
    return 0;
#else
    (void)net; (void)run;
    snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "seccomp: this processor is not supported");
    return -1;
#endif
}

int32_t hsy_sandbox_apply(const char* read, const char* write, int32_t net, int32_t run, int32_t best_effort);
int32_t hsy_sandbox_apply(const char* read, const char* write, int32_t net, int32_t run, int32_t best_effort) {
    long abi = syscall(SYS_landlock_create_ruleset, NULL, 0, LANDLOCK_CREATE_RULESET_VERSION);
    int32_t missing = 0;
#ifndef HSY_SANDBOX_ARCH
    if (!net || !run) missing |= (!net ? 2 : 0) | (!run ? 4 : 0);
#endif
    if (abi < 1) missing |= 1;
    if (missing && !best_effort) {
        snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "%s", (missing & 1) ? "this kernel has no Landlock (Linux 5.13 or later, enabled)" : "seccomp filters are not supported on this processor");
        return -1;
    }
    if (prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0) {
        snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "no_new_privs: %s", strerror(errno));
        return -1;
    }
    int rules = -1;
    if (!(missing & 1) && (rules = hsy_sandbox_ruleset(read, write, "", 0, run, abi)) < 0) return -1;
    int failed = !(missing & 6) && (!net || !run) && hsy_sandbox_calls(net, run) != 0;
    if (!failed && rules >= 0) {
        failed = hsy_sandbox_others(rules) != 0;
        if (!failed && syscall(SYS_landlock_restrict_self, rules, 0) != 0) {
            snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "Landlock: %s", strerror(errno));
            failed = 1;
        }
    }
    if (rules >= 0) close(rules);
    return failed ? -1 : missing;
}

/* `sandbox.run`: the rules for the next program this thread starts, kept until it has ended. */
typedef struct { char* read; char* write; char* exec; int net; int run; int system; long abi; } hsy_sandbox_spawn_rules;
static _Thread_local hsy_sandbox_spawn_rules hsy_sandbox_next;
static _Thread_local hsy_spawn_hook hsy_sandbox_hook;

static char* hsy_sandbox_copy(const char* text) {
    size_t n = strlen(text) + 1;
    char* out = malloc(n);
    if (!out) hsy_panic("out of memory");
    memcpy(out, text, n);
    return out;
}

/* In the child, before the program: no new privileges, Landlock, then seccomp for the network
   (starting programs is held back by Landlock, which lets only `exec` run). */
static int hsy_sandbox_child(void* arg) {
    hsy_sandbox_spawn_rules* r = arg;
    if (prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0) return errno ? errno : EPERM;
    if (hsy_sandbox_files(r->read, r->write, r->exec, r->system, r->run, r->abi) != 0) return errno ? errno : EPERM;
    if (!r->net && hsy_sandbox_calls(0, 1) != 0) return errno ? errno : EPERM;
    return 0;
}

static void* hsy_sandbox_no_attributes(void* arg) { (void)arg; return NULL; }
static int hsy_sandbox_no_start(void* arg, void* process) { (void)arg; (void)process; return 0; }

static void hsy_sandbox_finished(void* arg) {
    hsy_sandbox_spawn_rules* r = arg;
    free(r->read);
    free(r->write);
    free(r->exec);
    memset(r, 0, sizeof *r);
}

int32_t hsy_sandbox_spawn(const char* read, const char* write, const char* exec, int32_t net, int32_t run, int32_t system);
int32_t hsy_sandbox_spawn(const char* read, const char* write, const char* exec, int32_t net, int32_t run, int32_t system) {
    long abi = syscall(SYS_landlock_create_ruleset, NULL, 0, LANDLOCK_CREATE_RULESET_VERSION);
    if (abi < 1) {
        snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "this kernel has no Landlock (Linux 5.13 or later, enabled)");
        return -1;
    }
#ifndef HSY_SANDBOX_ARCH
    if (!net) {
        snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "seccomp filters are not supported on this processor");
        return -1;
    }
#endif
    hsy_sandbox_finished(&hsy_sandbox_next);
    hsy_sandbox_next = (hsy_sandbox_spawn_rules){ hsy_sandbox_copy(read), hsy_sandbox_copy(write), hsy_sandbox_copy(exec), net, run, system, abi };
    hsy_sandbox_hook = (hsy_spawn_hook){ hsy_sandbox_child, hsy_sandbox_no_attributes, hsy_sandbox_no_start, hsy_sandbox_finished, &hsy_sandbox_next };
    hsy_next_spawn = &hsy_sandbox_hook;
    return 0;
}

#elif defined(__APPLE__)
/* The sandbox of macOS, through a profile written for the call. `sandbox_init` is deprecated,
   but browsers still use it. */
int sandbox_init(const char* profile, uint64_t flags, char** errorbuf);
void sandbox_free_error(char* errorbuf);

static void hsy_sandbox_append(char** out, size_t* len, size_t* cap, const char* text) {
    size_t n = strlen(text);
    if (*len + n + 1 > *cap) {
        size_t next = (*cap ? *cap : 256);
        while (*len + n + 1 > next) next *= 2;
        *out = realloc(*out, next);
        if (!*out) hsy_panic("out of memory");
        *cap = next;
    }
    memcpy(*out + *len, text, n + 1);
    *len += n;
}

/* `(kind "a") (kind "b")` for each path, quotes and backslashes escaped. */
static void hsy_sandbox_paths(char** out, size_t* len, size_t* cap, const char* kind, const char* paths) {
    const char* p = paths;
    while (*p) {
        hsy_sandbox_append(out, len, cap, " (");
        hsy_sandbox_append(out, len, cap, kind);
        hsy_sandbox_append(out, len, cap, " \"");
        while (*p && *p != '\n') {
            char c[3] = { 0 };
            if (*p == '"' || *p == '\\') { c[0] = '\\'; c[1] = *p; } else c[0] = *p;
            hsy_sandbox_append(out, len, cap, c);
            p++;
        }
        hsy_sandbox_append(out, len, cap, "\")");
        if (*p == '\n') p++;
    }
}

/* The profile: everything allowed, then the reading and writing of what is not given refused,
   the network and starting programs too unless allowed; the last rule that matches wins. */
static char* hsy_sandbox_profile(const char* read, const char* write, const char* exec, int net, int run, int system) {
    char* profile = NULL;
    size_t len = 0, cap = 0;
    hsy_sandbox_append(&profile, &len, &cap, "(version 1)\n(allow default)\n(deny file-read-data (require-not (require-any (literal \"/\")");
    hsy_sandbox_paths(&profile, &len, &cap, "subpath", read);
    hsy_sandbox_paths(&profile, &len, &cap, "subpath", write);
    hsy_sandbox_paths(&profile, &len, &cap, "literal", exec);
    if (system) hsy_sandbox_append(&profile, &len, &cap, " (subpath \"/usr\") (subpath \"/System\") (subpath \"/Library/Apple\") (subpath \"/private/var/db/dyld\") (literal \"/dev/urandom\") (literal \"/dev/random\") (literal \"/dev/zero\") (literal \"/dev/null\")");
    hsy_sandbox_append(&profile, &len, &cap, ")))\n(deny file-write* (require-not (require-any (literal \"/dev/null\")");
    hsy_sandbox_paths(&profile, &len, &cap, "subpath", write);
    hsy_sandbox_append(&profile, &len, &cap, ")))\n");
    if (!net) hsy_sandbox_append(&profile, &len, &cap, "(deny network-outbound (remote ip))\n(deny network-inbound (local ip))\n(deny network-bind (local ip))\n");
    if (!run) {
        hsy_sandbox_append(&profile, &len, &cap, "(deny process-exec*)\n");
        if (*exec) {
            hsy_sandbox_append(&profile, &len, &cap, "(allow process-exec");
            hsy_sandbox_paths(&profile, &len, &cap, "literal", exec);
            hsy_sandbox_append(&profile, &len, &cap, ")\n");
        }
    }
    return profile;
}

int32_t hsy_sandbox_apply(const char* read, const char* write, int32_t net, int32_t run, int32_t best_effort);
int32_t hsy_sandbox_apply(const char* read, const char* write, int32_t net, int32_t run, int32_t best_effort) {
    (void)best_effort;
    char* profile = hsy_sandbox_profile(read, write, "", net, run, 1);
    char* error = NULL;
    int result = sandbox_init(profile, 0, &error);
    free(profile);
    if (result != 0) {
        snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "sandbox_init: %.400s", error ? error : "refused");
        if (error) sandbox_free_error(error);
        return -1;
    }
    return 0;
}

/* `sandbox.run`: the profile is written before the child is made, which only applies it. */
static _Thread_local char* hsy_sandbox_next;
static _Thread_local hsy_spawn_hook hsy_sandbox_hook;

static int hsy_sandbox_child(void* arg) {
    char* error = NULL;
    return sandbox_init((const char*)arg, 0, &error) == 0 ? 0 : EPERM;
}

static void* hsy_sandbox_no_attributes(void* arg) { (void)arg; return NULL; }
static int hsy_sandbox_no_start(void* arg, void* process) { (void)arg; (void)process; return 0; }

static void hsy_sandbox_finished(void* arg) {
    (void)arg;
    free(hsy_sandbox_next);
    hsy_sandbox_next = NULL;
}

int32_t hsy_sandbox_spawn(const char* read, const char* write, const char* exec, int32_t net, int32_t run, int32_t system);
int32_t hsy_sandbox_spawn(const char* read, const char* write, const char* exec, int32_t net, int32_t run, int32_t system) {
    hsy_sandbox_finished(NULL);
    hsy_sandbox_next = hsy_sandbox_profile(read, write, exec, net, run, system);
    hsy_sandbox_hook = (hsy_spawn_hook){ hsy_sandbox_child, hsy_sandbox_no_attributes, hsy_sandbox_no_start, hsy_sandbox_finished, hsy_sandbox_next };
    hsy_next_spawn = &hsy_sandbox_hook;
    return 0;
}

#elif defined(_WIN32)
#include <windows.h>
#include <aclapi.h>
#include <sddl.h>
#include <userenv.h>

/* A running Windows program cannot take away its own access to files or the network: only
   starting other programs, refused by a job that holds one process at most. */
int32_t hsy_sandbox_apply(const char* read, const char* write, int32_t net, int32_t run, int32_t best_effort);
int32_t hsy_sandbox_apply(const char* read, const char* write, int32_t net, int32_t run, int32_t best_effort) {
    (void)read; (void)write;
    int32_t missing = 1 | (!net ? 2 : 0);
    if (!best_effort) {
        snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "Windows cannot restrict a running program's files%s: only `run=False` applies there, with `best_effort=True`", net ? "" : " and network");
        return -1;
    }
    if (!run) {
        HANDLE job = CreateJobObjectA(NULL, NULL);
        JOBOBJECT_BASIC_LIMIT_INFORMATION limit = { 0 };
        limit.LimitFlags = JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
        limit.ActiveProcessLimit = 1;
        if (!job || !SetInformationJobObject(job, JobObjectBasicLimitInformation, &limit, sizeof limit) || !AssignProcessToJobObject(job, GetCurrentProcess())) {
            snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "job object: error %lu", (unsigned long)GetLastError());
            return -1;
        }
    }
    return missing;
}

/* `sandbox.run`: the program starts in an AppContainer of its own, which reaches nothing of the
   user's but what is given: its SID is added to the access list of each path given, and taken
   out again once the program has ended, with the container. The network is a capability given
   with `net`; `run=False` puts it in a job that holds one process. */
typedef struct {
    WCHAR name[96];
    PSID container;
    SID_AND_ATTRIBUTES capabilities[2];
    BYTE capability_sids[2][SECURITY_MAX_SID_SIZE];
    SECURITY_CAPABILITIES security;
    LPPROC_THREAD_ATTRIBUTE_LIST attributes;
    char* granted;
    HANDLE job;
    int run;
} hsy_sandbox_spawn_rules;
static _Thread_local hsy_sandbox_spawn_rules hsy_sandbox_next;
static _Thread_local hsy_spawn_hook hsy_sandbox_hook;

/* Gives (or with `revoke`, takes back) the container's access to each path of `paths`. */
static int hsy_sandbox_grant(PSID sid, const char* paths, DWORD rights, int revoke) {
    const char* p = paths;
    while (*p) {
        const char* end = strchr(p, '\n');
        size_t n = end ? (size_t)(end - p) : strlen(p);
        char path[MAX_PATH * 4];
        if (n >= sizeof path) return -1;
        memcpy(path, p, n);
        path[n] = 0;
        PACL old = NULL, updated = NULL;
        PSECURITY_DESCRIPTOR sd = NULL;
        if (GetNamedSecurityInfoA(path, SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, NULL, NULL, &old, NULL, &sd) != ERROR_SUCCESS) {
            if (revoke) goto next;
            snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "%.400s: its access list cannot be read", path);
            return -1;
        }
        EXPLICIT_ACCESS_A access;
        memset(&access, 0, sizeof access);
        access.grfAccessPermissions = rights;
        access.grfAccessMode = revoke ? REVOKE_ACCESS : GRANT_ACCESS;
        access.grfInheritance = SUB_CONTAINERS_AND_OBJECTS_INHERIT;
        access.Trustee.TrusteeForm = TRUSTEE_IS_SID;
        access.Trustee.TrusteeType = TRUSTEE_IS_WELL_KNOWN_GROUP;
        access.Trustee.ptstrName = (LPSTR)sid;
        DWORD done = SetEntriesInAclA(1, &access, old, &updated);
        if (done == ERROR_SUCCESS) done = SetNamedSecurityInfoA(path, SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, NULL, NULL, updated, NULL);
        LocalFree(updated);
        LocalFree(sd);
        if (done != ERROR_SUCCESS && !revoke) {
            snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "%.400s: its access list cannot be changed (error %lu)", path, (unsigned long)done);
            return -1;
        }
    next:
        p += n;
        if (*p == '\n') p++;
    }
    return 0;
}

static void* hsy_sandbox_attributes(void* arg) { return ((hsy_sandbox_spawn_rules*)arg)->attributes; }

static int hsy_sandbox_started(void* arg, void* process) {
    hsy_sandbox_spawn_rules* r = arg;
    if (r->run) return 0;
    r->job = CreateJobObjectA(NULL, NULL);
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION limit;
    memset(&limit, 0, sizeof limit);
    limit.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_ACTIVE_PROCESS | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    limit.BasicLimitInformation.ActiveProcessLimit = 1;
    if (!r->job || !SetInformationJobObject(r->job, JobObjectExtendedLimitInformation, &limit, sizeof limit) || !AssignProcessToJobObject(r->job, (HANDLE)process)) return -1;
    return 0;
}

static void hsy_sandbox_finished(void* arg) {
    hsy_sandbox_spawn_rules* r = arg;
    if (r->granted) {
        hsy_sandbox_grant(r->container, r->granted, 0, 1);
        free(r->granted);
    }
    if (r->attributes) {
        DeleteProcThreadAttributeList(r->attributes);
        free(r->attributes);
    }
    if (r->job) CloseHandle(r->job);
    if (r->container) {
        FreeSid(r->container);
        DeleteAppContainerProfile(r->name);
    }
    memset(r, 0, sizeof *r);
}

int32_t hsy_sandbox_spawn(const char* read, const char* write, const char* exec, int32_t net, int32_t run, int32_t system);
int32_t hsy_sandbox_spawn(const char* read, const char* write, const char* exec, int32_t net, int32_t run, int32_t system) {
    (void)system;
    static volatile LONG count;
    hsy_sandbox_spawn_rules* r = &hsy_sandbox_next;
    hsy_sandbox_finished(r);
    r->run = run;
    swprintf(r->name, 96, L"hesychia.sandbox.%lu.%ld", (unsigned long)GetCurrentProcessId(), (long)InterlockedIncrement(&count));
    HRESULT made = CreateAppContainerProfile(r->name, r->name, L"Hesychia sandbox", NULL, 0, &r->container);
    if (made == HRESULT_FROM_WIN32(ERROR_ALREADY_EXISTS)) made = DeriveAppContainerSidFromAppContainerName(r->name, &r->container);
    if (FAILED(made)) {
        r->container = NULL;
        snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "AppContainer: error 0x%08lx", (unsigned long)made);
        return -1;
    }
    DWORD count_caps = 0;
    if (net) {
        WELL_KNOWN_SID_TYPE kinds[2] = { WinCapabilityInternetClientSid, WinCapabilityInternetClientServerSid };
        for (int i = 0; i < 2; i++) {
            DWORD size = SECURITY_MAX_SID_SIZE;
            if (CreateWellKnownSid(kinds[i], NULL, r->capability_sids[i], &size)) {
                r->capabilities[count_caps].Sid = r->capability_sids[i];
                r->capabilities[count_caps].Attributes = SE_GROUP_ENABLED;
                count_caps++;
            }
        }
    }
    r->security.AppContainerSid = r->container;
    r->security.Capabilities = count_caps ? r->capabilities : NULL;
    r->security.CapabilityCount = count_caps;
    SIZE_T size = 0;
    InitializeProcThreadAttributeList(NULL, 1, 0, &size);
    r->attributes = malloc(size);
    if (!r->attributes || !InitializeProcThreadAttributeList(r->attributes, 1, 0, &size) ||
        !UpdateProcThreadAttribute(r->attributes, 0, PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, &r->security, sizeof r->security, NULL, NULL)) {
        free(r->attributes);
        r->attributes = NULL;
        hsy_sandbox_finished(r);
        snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "AppContainer: its attributes cannot be set");
        return -1;
    }
    /* Everything given, kept to be taken back: reading and starting under `read` and `exec`,
       everything under `write`. */
    size_t total = strlen(read) + strlen(write) + strlen(exec) + 3;
    r->granted = malloc(total);
    if (!r->granted) hsy_panic("out of memory");
    snprintf(r->granted, total, "%s%s%s%s%s", read, *read && (*write || *exec) ? "\n" : "", write, *write && *exec ? "\n" : "", exec);
    if (hsy_sandbox_grant(r->container, read, GENERIC_READ | GENERIC_EXECUTE, 0) != 0 ||
        hsy_sandbox_grant(r->container, exec, GENERIC_READ | GENERIC_EXECUTE, 0) != 0 ||
        hsy_sandbox_grant(r->container, write, GENERIC_ALL, 0) != 0) {
        hsy_sandbox_finished(r);
        return -1;
    }
    hsy_sandbox_hook = (hsy_spawn_hook){ NULL, hsy_sandbox_attributes, hsy_sandbox_started, hsy_sandbox_finished, r };
    hsy_next_spawn = &hsy_sandbox_hook;
    return 0;
}

#else
int32_t hsy_sandbox_apply(const char* read, const char* write, int32_t net, int32_t run, int32_t best_effort);
int32_t hsy_sandbox_apply(const char* read, const char* write, int32_t net, int32_t run, int32_t best_effort) {
    (void)read; (void)write; (void)net; (void)run;
    if (!best_effort) {
        snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "this system has no sandbox Hesychia knows");
        return -1;
    }
    return 7;
}

int32_t hsy_sandbox_spawn(const char* read, const char* write, const char* exec, int32_t net, int32_t run, int32_t system);
int32_t hsy_sandbox_spawn(const char* read, const char* write, const char* exec, int32_t net, int32_t run, int32_t system) {
    (void)read; (void)write; (void)exec; (void)net; (void)run; (void)system;
    snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "this system has no sandbox Hesychia knows");
    return -1;
}
#endif
