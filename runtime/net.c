#ifdef _WIN32
#include <winsock2.h>
#include <ws2tcpip.h>
#include <pthread.h>
typedef SOCKET hsy_sock;
#define HSY_NO_SOCKET INVALID_SOCKET
#define hsy_sock_close closesocket
#define HSY_NO_SIGNAL 0
#else
#include <pthread.h>
#include <sys/types.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <poll.h>
#include <netdb.h>
#include <unistd.h>
#include <fcntl.h>
typedef int hsy_sock;
#define HSY_NO_SOCKET (-1)
#define hsy_sock_close close
#ifdef MSG_NOSIGNAL
#define HSY_NO_SIGNAL MSG_NOSIGNAL
#else
#define HSY_NO_SIGNAL 0
#endif
#endif

static __thread char hsy_net_reason[256];
static __thread char hsy_net_name[1100];

/* The reason the system gives for the last failure. */
static void hsy_net_failed(void) {
#ifdef _WIN32
    int code = WSAGetLastError();
    if (code == WSAETIMEDOUT || code == WSAEWOULDBLOCK) {
        snprintf(hsy_net_reason, sizeof hsy_net_reason, "timed out");
        return;
    }
    DWORD n = FormatMessageA(FORMAT_MESSAGE_FROM_SYSTEM | FORMAT_MESSAGE_IGNORE_INSERTS, NULL, (DWORD)code, 0,
                             hsy_net_reason, sizeof hsy_net_reason, NULL);
    while (n > 0 && (hsy_net_reason[n - 1] == '\n' || hsy_net_reason[n - 1] == '\r' || hsy_net_reason[n - 1] == '.'))
        hsy_net_reason[--n] = 0;
    if (n == 0) snprintf(hsy_net_reason, sizeof hsy_net_reason, "network error %d", code);
#else
    bool late = errno == EAGAIN || errno == EWOULDBLOCK || errno == ETIMEDOUT || errno == EINPROGRESS;
    snprintf(hsy_net_reason, sizeof hsy_net_reason, "%s", late ? "timed out" : strerror(errno));
#endif
}

/* Waits until `s` can be read (or written, with `writing`), `seconds` at most; 0 waits without
   limit. */
static bool hsy_net_ready(hsy_sock s, double seconds, bool writing) {
#ifdef _WIN32
    /* A connection refused shows among the exceptions, and nowhere else. */
    fd_set set, refused;
    FD_ZERO(&set);
    FD_SET(s, &set);
    refused = set;
    struct timeval limit;
    limit.tv_sec = (long)seconds;
    limit.tv_usec = (long)((seconds - (double)(long)seconds) * 1e6);
    int found = select(0, writing ? NULL : &set, writing ? &set : NULL, writing ? &refused : NULL, seconds > 0 ? &limit : NULL);
#else
    /* `poll`, as `select` writes out of its sets for a socket numbered 1024 or more. */
    struct pollfd end = { s, writing ? POLLOUT : POLLIN, 0 };
    double wait = seconds * 1000.0;
    int found;
    do found = poll(&end, 1, seconds <= 0 ? -1 : wait > 2147483647.0 ? 2147483647 : wait < 1.0 ? 1 : (int)wait); while (found < 0 && errno == EINTR);
#endif
    if (found > 0) return true;
    if (found == 0) snprintf(hsy_net_reason, sizeof hsy_net_reason, "timed out");
    else hsy_net_failed();
    return false;
}

/* Reads and writes on `s` fail once they have waited `seconds`; 0 waits without limit. */
static void hsy_net_limit(hsy_sock s, double seconds) {
    if (seconds <= 0) return;
#ifdef _WIN32
    DWORD limit = (DWORD)(seconds * 1000.0);
    if (limit == 0) limit = 1;
#else
    struct timeval limit;
    limit.tv_sec = (long)seconds;
    limit.tv_usec = (long)((seconds - (double)(long)seconds) * 1e6);
    if (limit.tv_sec == 0 && limit.tv_usec == 0) limit.tv_usec = 1;
#endif
    setsockopt(s, SOL_SOCKET, SO_RCVTIMEO, (const char*)&limit, sizeof limit);
    setsockopt(s, SOL_SOCKET, SO_SNDTIMEO, (const char*)&limit, sizeof limit);
}

/* `connect` that gives up after `seconds`, when there is a limit. */
static int hsy_net_reach(hsy_sock s, const struct sockaddr* address, socklen_t len, double seconds) {
    if (seconds <= 0) return connect(s, address, len);
#ifdef _WIN32
    u_long on = 1, off = 0;
    ioctlsocket(s, FIONBIO, &on);
    int done = connect(s, address, len);
    bool waiting = done != 0 && WSAGetLastError() == WSAEWOULDBLOCK;
#else
    int flags = fcntl(s, F_GETFL, 0);
    fcntl(s, F_SETFL, flags | O_NONBLOCK);
    int done = connect(s, address, len);
    bool waiting = done != 0 && errno == EINPROGRESS;
#endif
    if (waiting) {
        done = -1;
        if (hsy_net_ready(s, seconds, true)) {
            int problem = 0;
            socklen_t size = sizeof problem;
            getsockopt(s, SOL_SOCKET, SO_ERROR, (char*)&problem, &size);
            if (problem == 0) done = 0;
#ifdef _WIN32
            else WSASetLastError(problem);
#else
            else errno = problem;
#endif
            if (problem != 0) hsy_net_failed();
        }
    } else if (done != 0) {
        hsy_net_failed();
    }
#ifdef _WIN32
    ioctlsocket(s, FIONBIO, &off);
#else
    fcntl(s, F_SETFL, flags);
#endif
    return done;
}

const uint8_t* hsy_net_error(void);
const uint8_t* hsy_conn_error(void);
const uint8_t* hsy_net_error(void) { return (const uint8_t*)hsy_net_reason; }
const uint8_t* hsy_conn_error(void) { return (const uint8_t*)hsy_net_reason; }

static struct addrinfo* hsy_net_resolve(const char* host, int32_t port, int type, int family, bool passive) {
#ifdef _WIN32
    WSADATA started;
    WSAStartup(MAKEWORD(2, 2), &started);
#endif
    if (port < 0 || port > 65535) {
        snprintf(hsy_net_reason, sizeof hsy_net_reason, "the port %d is not between 0 and 65535", (int)port);
        return NULL;
    }
    char service[8];
    snprintf(service, sizeof service, "%d", (int)port);
    struct addrinfo hints;
    memset(&hints, 0, sizeof hints);
    hints.ai_family = family;
    hints.ai_socktype = type;
    hints.ai_flags = passive ? AI_PASSIVE : 0;
    struct addrinfo* found = NULL;
    int code = getaddrinfo(host[0] ? host : NULL, service, &hints, &found);
    if (code != 0) {
        snprintf(hsy_net_reason, sizeof hsy_net_reason, "%s", gai_strerror(code));
        return NULL;
    }
    return found;
}

/* The programs started by this one do not inherit its connections. */
static void hsy_sock_keep(hsy_sock s) {
#ifdef _WIN32
    SetHandleInformation((HANDLE)s, HANDLE_FLAG_INHERIT, 0);
#else
    fcntl(s, F_SETFD, FD_CLOEXEC);
#endif
}

static hsy_sock hsy_net_socket(const struct addrinfo* a) {
    hsy_sock s = socket(a->ai_family, a->ai_socktype, a->ai_protocol);
    if (s != HSY_NO_SOCKET) hsy_sock_keep(s);
#ifdef SO_NOSIGPIPE
    if (s != HSY_NO_SOCKET) {
        int on = 1;
        setsockopt(s, SOL_SOCKET, SO_NOSIGPIPE, &on, sizeof on);
    }
#endif
    return s;
}

/* `host:port`, or `[host]:port` for IPv6, as numbers. */
static const uint8_t* hsy_net_text(const struct sockaddr* a, socklen_t len) {
    char host[1025], port[32];
    if (getnameinfo(a, len, host, sizeof host, port, sizeof port, NI_NUMERICHOST | NI_NUMERICSERV) != 0)
        snprintf(hsy_net_name, sizeof hsy_net_name, "?");
    else
        snprintf(hsy_net_name, sizeof hsy_net_name, a->sa_family == AF_INET6 ? "[%s]:%s" : "%s:%s", host, port);
    return (const uint8_t*)hsy_net_name;
}

/* A socket for the first address of `host` that takes it: connected, or bound. -1 on failure. */
static int64_t hsy_net_open(const char* host, int32_t port, int type, bool bind_it, double seconds) {
    struct addrinfo* found = hsy_net_resolve(host, port, type, AF_UNSPEC, bind_it);
    if (!found) return -1;
    hsy_sock s = HSY_NO_SOCKET;
    for (struct addrinfo* a = found; a; a = a->ai_next) {
        s = hsy_net_socket(a);
        if (s == HSY_NO_SOCKET) {
            hsy_net_failed();
            continue;
        }
#ifndef _WIN32
        if (bind_it) {
            int on = 1;
            setsockopt(s, SOL_SOCKET, SO_REUSEADDR, &on, sizeof on);
        }
#endif
        int done;
        if (bind_it) {
            done = bind(s, a->ai_addr, (socklen_t)a->ai_addrlen);
            if (done != 0) hsy_net_failed();
        } else {
            done = hsy_net_reach(s, a->ai_addr, (socklen_t)a->ai_addrlen, seconds);
            if (done != 0 && seconds <= 0) hsy_net_failed();
        }
        if (done == 0) {
            hsy_net_limit(s, seconds);
            break;
        }
        hsy_sock_close(s);
        s = HSY_NO_SOCKET;
    }
    freeaddrinfo(found);
    return s == HSY_NO_SOCKET ? -1 : (int64_t)s;
}

int64_t hsy_net_connect(const char* host, int32_t port, double seconds);
int64_t hsy_net_listen(const char* host, int32_t port);
int64_t hsy_net_accept(int64_t listener, double seconds);
int64_t hsy_net_first(const int64_t* socks, size_t count, double seconds);
int64_t hsy_net_udp(const char* host, int32_t port, double seconds);
int hsy_net_send(int64_t s, const uint8_t* data, size_t n, const char* host, int32_t port);
int64_t hsy_net_receive(int64_t s, uint8_t* out, size_t size);
const uint8_t* hsy_net_peer(int64_t s);
const uint8_t* hsy_net_sender(void);
void hsy_net_close(int64_t s);
uint8_t* hsy_net_wrap(int64_t s);

/* Which of `count` sockets, 60 at most, can be read first, `seconds` being waited; -1 for none. */
int64_t hsy_net_first(const int64_t* socks, size_t count, double seconds) {
#ifdef _WIN32
    fd_set set;
    FD_ZERO(&set);
    for (size_t i = 0; i < count; i++) FD_SET((hsy_sock)socks[i], &set);
    struct timeval limit;
    limit.tv_sec = (long)seconds;
    limit.tv_usec = (long)((seconds - (double)(long)seconds) * 1e6);
    if (select(0, &set, NULL, NULL, &limit) <= 0) return -1;
    for (size_t i = 0; i < count; i++) if (FD_ISSET((hsy_sock)socks[i], &set)) return (int64_t)i;
#else
    struct pollfd ends[60];
    for (size_t i = 0; i < count; i++) ends[i] = (struct pollfd){ (int)socks[i], POLLIN, 0 };
    /* A signal ends the wait early: the caller looks whether it asks to stop. */
    if (poll(ends, (nfds_t)count, (int)(seconds * 1000.0)) <= 0) return -1;
    for (size_t i = 0; i < count; i++) if (ends[i].revents) return (int64_t)i;
#endif
    return -1;
}

int64_t hsy_net_connect(const char* host, int32_t port, double seconds) {
    return hsy_net_open(host, port, SOCK_STREAM, false, seconds);
}

int64_t hsy_net_listen(const char* host, int32_t port) {
    int64_t s = hsy_net_open(host, port, SOCK_STREAM, true, 0);
    if (s >= 0 && listen((hsy_sock)s, 128) != 0) {
        hsy_net_failed();
        hsy_sock_close((hsy_sock)s);
        return -1;
    }
    return s;
}

int64_t hsy_net_accept(int64_t listener, double seconds) {
    if (seconds > 0 && !hsy_net_ready((hsy_sock)listener, seconds, false)) return -1;
    hsy_sock s = accept((hsy_sock)listener, NULL, NULL);
    if (s == HSY_NO_SOCKET) {
        hsy_net_failed();
        return -1;
    }
    hsy_sock_keep(s);
#ifdef SO_NOSIGPIPE
    int on = 1;
    setsockopt(s, SOL_SOCKET, SO_NOSIGPIPE, &on, sizeof on);
#endif
    hsy_net_limit(s, seconds);
    return (int64_t)s;
}

const uint8_t* hsy_net_peer(int64_t s) {
    struct sockaddr_storage a;
    socklen_t len = sizeof a;
    if (getpeername((hsy_sock)s, (struct sockaddr*)&a, &len) != 0) return (const uint8_t*)"?";
    return hsy_net_text((struct sockaddr*)&a, len);
}

int64_t hsy_net_udp(const char* host, int32_t port, double seconds) {
    return hsy_net_open(host, port, SOCK_DGRAM, true, seconds);
}

int hsy_net_send(int64_t s, const uint8_t* data, size_t n, const char* host, int32_t port) {
    struct sockaddr_storage own;
    socklen_t len = sizeof own;
    int family = getsockname((hsy_sock)s, (struct sockaddr*)&own, &len) == 0 ? own.ss_family : AF_UNSPEC;
    struct addrinfo* found = hsy_net_resolve(host, port, SOCK_DGRAM, family, false);
    if (!found) return -1;
    long sent = (long)sendto((hsy_sock)s, (const char*)data, (int)n, 0, found->ai_addr, (socklen_t)found->ai_addrlen);
    freeaddrinfo(found);
    if (sent < 0) {
        hsy_net_failed();
        return -1;
    }
    return 0;
}

int64_t hsy_net_receive(int64_t s, uint8_t* out, size_t size) {
    struct sockaddr_storage from;
    socklen_t len = sizeof from;
    long n = (long)recvfrom((hsy_sock)s, (char*)out, (int)size, 0, (struct sockaddr*)&from, &len);
    if (n < 0) {
        hsy_net_failed();
        return -1;
    }
    hsy_net_text((struct sockaddr*)&from, len);
    return n;
}

const uint8_t* hsy_net_sender(void) { return (const uint8_t*)hsy_net_name; }

void hsy_net_close(int64_t s) { hsy_sock_close((hsy_sock)s); }

/* A connection as `io` reads it: through a buffer. `tls`, when set, is the TLS session that
   reads and writes go through, with its own functions: the code that sets it is only in the
   programs that open TLS connections, and only they are linked with the TLS library. */
typedef struct hsy_conn {
    hsy_sock sock;
    pthread_mutex_t reading; /* held while the buffer is read or filled: `&f` may go to several threads */
    size_t len, pos;
    bool failed;
    void* tls;
    long (*tls_recv)(void* tls, uint8_t* out, size_t n);
    long (*tls_send)(void* tls, const uint8_t* data, size_t n);
    void (*tls_close)(void* tls);
    uint8_t data[4096];
} hsy_conn;

uint8_t* hsy_net_wrap(int64_t s) {
    hsy_conn* c = hsy_alloc(sizeof *c);
    c->sock = (hsy_sock)s;
    pthread_mutex_init(&c->reading, NULL);
    c->len = c->pos = 0;
    c->failed = false;
    c->tls = NULL;
    c->tls_recv = NULL;
    c->tls_send = NULL;
    c->tls_close = NULL;
    return (uint8_t*)c;
}

/* Server TLS, set by the TLS code when a program makes a TLS listener: an accepted socket is
   wrapped through the listener's context, and the context freed with the listener. */
static uint8_t* (*hsy_tls_accept_hook)(int64_t s, uint8_t* context) = NULL;
static void (*hsy_tls_free_hook)(uint8_t* context) = NULL;

uint8_t* hsy_net_accepted(int64_t s, uint8_t* context);
void hsy_net_free_context(uint8_t* context);

/* The connection of an accepted socket: TLS when the listener has a context; NULL if its
   handshake failed. */
uint8_t* hsy_net_accepted(int64_t s, uint8_t* context) {
    if (context && hsy_tls_accept_hook) return hsy_tls_accept_hook(s, context);
    return hsy_net_wrap(s);
}

void hsy_net_free_context(uint8_t* context) {
    if (context && hsy_tls_free_hook) hsy_tls_free_hook(context);
}

/* Bytes in the buffer, waiting for some if it is empty; false at the end, or on a failure. */
static bool hsy_conn_fill(hsy_conn* c) {
    if (c->pos < c->len) return true;
    for (;;) {
        if (c->tls) {
            long n = c->tls_recv(c->tls, c->data, sizeof c->data);
            if (n > 0) {
                c->pos = 0;
                c->len = (size_t)n;
                return true;
            }
            if (n < 0) c->failed = true;
            return false;
        }
        long n = (long)recv(c->sock, (char*)c->data, (int)sizeof c->data, 0);
        if (n > 0) {
            c->pos = 0;
            c->len = (size_t)n;
            return true;
        }
#ifndef _WIN32
        if (n < 0 && errno == EINTR) continue;
#endif
        if (n < 0) {
            c->failed = true;
            hsy_net_failed();
        }
        return false;
    }
}

int hsy_conn_getc(uint8_t* conn);
size_t hsy_conn_read(uint8_t* out, size_t count, uint8_t* conn);
int hsy_conn_failed(uint8_t* conn);
void hsy_conn_close(uint8_t* conn);
void hsy_conn_shutdown(uint8_t* conn);

int hsy_conn_getc(uint8_t* conn) {
    hsy_conn* c = (hsy_conn*)conn;
    pthread_mutex_lock(&c->reading);
    int byte = hsy_conn_fill(c) ? c->data[c->pos++] : -1;
    pthread_mutex_unlock(&c->reading);
    return byte;
}

/* What the buffer holds, or what one wait brings, up to `count` bytes; 0 at the end. */
size_t hsy_conn_read(uint8_t* out, size_t count, uint8_t* conn) {
    hsy_conn* c = (hsy_conn*)conn;
    pthread_mutex_lock(&c->reading);
    size_t n = 0;
    if (hsy_conn_fill(c)) {
        n = c->len - c->pos < count ? c->len - c->pos : count;
        memcpy(out, c->data + c->pos, n);
        c->pos += n;
    }
    pthread_mutex_unlock(&c->reading);
    return n;
}

int hsy_conn_failed(uint8_t* conn) {
    hsy_conn* c = (hsy_conn*)conn;
    pthread_mutex_lock(&c->reading);
    int failed = c->failed;
    pthread_mutex_unlock(&c->reading);
    return failed;
}

int hsy_conn_write(uint8_t* conn, const uint8_t* data, size_t n) {
    hsy_conn* c = (hsy_conn*)conn;
    if (c->tls) return n == 0 ? 0 : (c->tls_send(c->tls, data, n) < 0 ? -1 : 0);
    while (n > 0) {
        long sent = (long)send(c->sock, (const char*)data, (int)(n > 65536 ? 65536 : n), HSY_NO_SIGNAL);
#ifndef _WIN32
        if (sent < 0 && errno == EINTR) continue;
#endif
        if (sent < 0) {
            hsy_net_failed();
            return -1;
        }
        data += sent;
        n -= (size_t)sent;
    }
    return 0;
}

void hsy_conn_close(uint8_t* conn) {
    hsy_conn* c = (hsy_conn*)conn;
    if (c->tls) c->tls_close(c->tls);
    hsy_sock_close(c->sock);
    pthread_mutex_destroy(&c->reading);
    free(c);
}

/* Half-closes both directions, waking any blocked read on this connection. */
void hsy_conn_shutdown(uint8_t* conn) {
    hsy_conn* c = (hsy_conn*)conn;
#ifdef _WIN32
    shutdown(c->sock, SD_BOTH);
#else
    shutdown(c->sock, SHUT_RDWR);
#endif
}

