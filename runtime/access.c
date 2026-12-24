/* Who owns a file and who may use it, for `defsec.integrity`: on Unix, its owner's uid and its
   mode in octal (setuid, setgid and sticky bits included); on Windows, its owner's SID and its
   DACL in SDDL. A link is described itself, and its target read. Kept per thread until
   `hsy_access_end`. */
#ifdef _WIN32
#include <windows.h>
#include <aclapi.h>
#include <sddl.h>
#else
#include <sys/stat.h>
#include <unistd.h>
#endif

static _Thread_local char hsy_access_owner_text[256];
static _Thread_local char* hsy_access_permissions_text;
static _Thread_local char hsy_access_target_text[4096];

/* Once what a query found has been read. */
void hsy_access_end(void);
void hsy_access_end(void) {
    free(hsy_access_permissions_text);
    hsy_access_permissions_text = NULL;
}

/* 0 when `path` was read. */
int hsy_access_query(const char* path);
int hsy_access_query(const char* path) {
    hsy_access_end();
    hsy_access_owner_text[0] = 0;
    hsy_access_target_text[0] = 0;
#ifdef _WIN32
    PSID owner = NULL;
    PACL dacl = NULL;
    PSECURITY_DESCRIPTOR sd = NULL;
    if (GetNamedSecurityInfoA(path, SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION, &owner, NULL, &dacl, NULL, &sd) != ERROR_SUCCESS) return -1;
    char* sid = NULL;
    if (owner && ConvertSidToStringSidA(owner, &sid)) {
        snprintf(hsy_access_owner_text, sizeof hsy_access_owner_text, "%s", sid);
        LocalFree(sid);
    }
    char* sddl = NULL;
    if (ConvertSecurityDescriptorToStringSecurityDescriptorA(sd, SDDL_REVISION_1, DACL_SECURITY_INFORMATION, &sddl, NULL)) {
        size_t n = strlen(sddl);
        hsy_access_permissions_text = malloc(n + 1);
        if (hsy_access_permissions_text) memcpy(hsy_access_permissions_text, sddl, n + 1);
        LocalFree(sddl);
    }
    LocalFree(sd);
    return 0;
#else
    struct stat st;
    if (lstat(path, &st) != 0) return -1;
    snprintf(hsy_access_owner_text, sizeof hsy_access_owner_text, "%lu", (unsigned long)st.st_uid);
    hsy_access_permissions_text = malloc(8);
    if (hsy_access_permissions_text) snprintf(hsy_access_permissions_text, 8, "%04o", (unsigned)(st.st_mode & 07777));
    if (S_ISLNK(st.st_mode)) {
        ssize_t n = readlink(path, hsy_access_target_text, sizeof hsy_access_target_text - 1);
        hsy_access_target_text[n > 0 ? n : 0] = 0;
    }
    return 0;
#endif
}

const char* hsy_access_owner(void);
const char* hsy_access_owner(void) { return hsy_access_owner_text; }

const char* hsy_access_permissions(void);
const char* hsy_access_permissions(void) { return hsy_access_permissions_text ? hsy_access_permissions_text : ""; }

const char* hsy_access_target(void);
const char* hsy_access_target(void) { return hsy_access_target_text; }
