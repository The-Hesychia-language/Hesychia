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
static int hsy_sandbox_allow(int fd, const char* paths, uint64_t rights) {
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

static int hsy_sandbox_files(const char* read, const char* write, int run, long abi) {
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
    int failed = hsy_sandbox_allow(fd, read, reading) != 0 || hsy_sandbox_allow(fd, write, writing) != 0;
    if (!failed && syscall(SYS_landlock_restrict_self, fd, 0) != 0) {
        snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "Landlock: %s", strerror(errno));
        failed = 1;
    }
    close(fd);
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
    if (prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &program) != 0) {
        snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "seccomp: %s", strerror(errno));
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
    if (!(missing & 1) && hsy_sandbox_files(read, write, run, abi) != 0) return -1;
    if (!(missing & 6) && (!net || !run) && hsy_sandbox_calls(net, run) != 0) return -1;
    return missing;
}

#elif defined(__APPLE__)
/* The sandbox of macOS, through a profile written for this call. `sandbox_init` is deprecated,
   but browsers still use it. */
int sandbox_init(const char* profile, uint64_t flags, char** errorbuf);
void sandbox_free_error(char* errorbuf);

static void hsy_sandbox_append(char** out, size_t* len, size_t* cap, const char* text) {
    size_t n = strlen(text);
    if (*len + n + 1 > *cap) {
        size_t next = (*cap ? *cap : 256);
        while (*len + n + 1 > next) next *= 2;
        *out = realloc(*out, next);
        if (!*out) hsy_panic();
        *cap = next;
    }
    memcpy(*out + *len, text, n + 1);
    *len += n;
}

/* `(subpath "a") (subpath "b")`, quotes and backslashes escaped. */
static void hsy_sandbox_subpaths(char** out, size_t* len, size_t* cap, const char* paths) {
    const char* p = paths;
    while (*p) {
        hsy_sandbox_append(out, len, cap, " (subpath \"");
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

int32_t hsy_sandbox_apply(const char* read, const char* write, int32_t net, int32_t run, int32_t best_effort);
int32_t hsy_sandbox_apply(const char* read, const char* write, int32_t net, int32_t run, int32_t best_effort) {
    (void)best_effort;
    char* profile = NULL;
    size_t len = 0, cap = 0;
    hsy_sandbox_append(&profile, &len, &cap, "(version 1)\n(allow default)\n(deny file-read-data (require-not (require-any (literal \"/\")");
    hsy_sandbox_subpaths(&profile, &len, &cap, read);
    hsy_sandbox_subpaths(&profile, &len, &cap, write);
    hsy_sandbox_append(&profile, &len, &cap, " (subpath \"/usr/lib\") (subpath \"/System\"))))\n(deny file-write* (require-not (require-any (literal \"/dev/null\")");
    hsy_sandbox_subpaths(&profile, &len, &cap, write);
    hsy_sandbox_append(&profile, &len, &cap, ")))\n");
    if (!net) hsy_sandbox_append(&profile, &len, &cap, "(deny network-outbound (remote ip))\n(deny network-inbound (local ip))\n(deny network-bind (local ip))\n");
    if (!run) hsy_sandbox_append(&profile, &len, &cap, "(deny process-exec*)\n");
    char* error = NULL;
    int result = sandbox_init(profile, 0, &error);
    free(profile);
    if (result != 0) {
        snprintf(hsy_sandbox_text, sizeof hsy_sandbox_text, "sandbox_init: %s", error ? error : "refused");
        if (error) sandbox_free_error(error);
        return -1;
    }
    return 0;
}

#elif defined(_WIN32)
#include <windows.h>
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
#endif
