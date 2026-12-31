#ifndef _WIN32
#include <arpa/inet.h>
#endif
#include <openssl/ssl.h>
#include <openssl/err.h>
#include <openssl/x509v3.h>
#include <openssl/pem.h>
#include <openssl/bn.h>
#include <pthread.h>

#if defined(_WIN32) && !defined(HSY_SSL_THREADS)
#define HSY_SSL_THREADS
/* OpenSSL keeps memory for each thread that uses it. As a DLL it frees it when the thread ends;
   linked into the program, it does not hear of the end: Windows calls the functions listed in this
   section, 3 being `DLL_THREAD_DETACH`. */
static void __stdcall hsy_ssl_thread(void* module, unsigned long why, void* reserved) {
    (void)module;
    (void)reserved;
    if (why == 3) OPENSSL_thread_stop();
}
__attribute__((section(".CRT$XLF"), used)) void (__stdcall* hsy_ssl_threads)(void*, unsigned long, void*) = hsy_ssl_thread;
#endif

/* OpenSSL's sessions are for one thread at a time, while a connection may be read by a thread and
   written by another, as `offsec.tube` does: `lock` is held for each use of `ssl`, and not while
   a read waits for the other side to write. */
typedef struct hsy_tls {
    SSL_CTX* ctx;
    SSL* ssl;
    hsy_sock sock;
    double seconds;    /* the limit of each read, 0 for none */
    pthread_mutex_t lock;
} hsy_tls;

/* OpenSSL writes to its socket with `write`, and one whose other side has left then sends this
   program the SIGPIPE that would end it, where the system has no option of the socket against it:
   any client could stop a server. The signal is held back in this thread around each call that
   may write, and taken when it came from there. */
#if defined(_WIN32) || defined(SO_NOSIGPIPE)
typedef int hsy_tls_hold;
static void hsy_tls_quiet(hsy_tls_hold* h) { (void)h; }
static void hsy_tls_loud(hsy_tls_hold* h) { (void)h; }
#else
#include <signal.h>
#include <time.h>
typedef struct { sigset_t before; bool waiting; } hsy_tls_hold;
static void hsy_tls_quiet(hsy_tls_hold* h) {
    sigset_t only, now;
    sigemptyset(&only);
    sigaddset(&only, SIGPIPE);
    sigpending(&now);
    h->waiting = sigismember(&now, SIGPIPE) == 1;
    pthread_sigmask(SIG_BLOCK, &only, &h->before);
}
static void hsy_tls_loud(hsy_tls_hold* h) {
    int reason = errno;
    sigset_t only;
    sigemptyset(&only);
    sigaddset(&only, SIGPIPE);
    struct timespec now = { 0, 0 };
    if (!h->waiting) while (sigtimedwait(&only, NULL, &now) < 0 && errno == EINTR) {}
    pthread_sigmask(SIG_SETMASK, &h->before, NULL);
    errno = reason;
}
#endif

/* Keeps the reason of a TLS failure: the certificate check, the library's, or the system's. */
static void hsy_tls_failed(SSL* ssl, int result, const char* doing) {
    long verified = ssl ? SSL_get_verify_result(ssl) : X509_V_OK;
    unsigned long code = ERR_peek_last_error();
    int kind = ssl ? SSL_get_error(ssl, result) : SSL_ERROR_SSL;
    if (verified != X509_V_OK) {
        snprintf(hsy_net_reason, sizeof hsy_net_reason, "certificate rejected: %s",
                 X509_verify_cert_error_string(verified));
    } else if (kind == SSL_ERROR_WANT_READ || kind == SSL_ERROR_WANT_WRITE) {
        /* A blocking socket only asks to wait again when its time limit is reached. */
        snprintf(hsy_net_reason, sizeof hsy_net_reason, "timed out");
    } else if (kind == SSL_ERROR_SYSCALL && code == 0) {
        hsy_net_failed();
        if (result == 0) snprintf(hsy_net_reason, sizeof hsy_net_reason, "connection closed during %s", doing);
    } else if (code != 0) {
        char text[200];
        ERR_error_string_n(code, text, sizeof text);
        snprintf(hsy_net_reason, sizeof hsy_net_reason, "TLS %s failed: %s", doing, text);
    } else {
        snprintf(hsy_net_reason, sizeof hsy_net_reason, "TLS %s failed", doing);
    }
    ERR_clear_error();
}

static long hsy_tls_recv(void* tls, uint8_t* out, size_t n) {
    hsy_tls* t = tls;
    for (;;) {
        pthread_mutex_lock(&t->lock);
        bool waiting = SSL_has_pending(t->ssl) == 1;
        pthread_mutex_unlock(&t->lock);
        if (!waiting && !hsy_net_ready(t->sock, t->seconds, false)) return -1;
        pthread_mutex_lock(&t->lock);
        long result = -1;
        hsy_tls_hold hold;
        hsy_tls_quiet(&hold);
        int got = SSL_read(t->ssl, out, n > 65536 ? 65536 : (int)n);
        hsy_tls_loud(&hold);
        int kind = got > 0 ? SSL_ERROR_NONE : SSL_get_error(t->ssl, got);
        if (got > 0) result = got;
        else if (kind == SSL_ERROR_ZERO_RETURN) result = 0;
        else if (kind != SSL_ERROR_WANT_READ) hsy_tls_failed(t->ssl, got, "read");
        pthread_mutex_unlock(&t->lock);
        /* What came was for TLS itself, such as a session ticket: waits for more. */
        if (kind != SSL_ERROR_WANT_READ) return result;
    }
}

static long hsy_tls_send(void* tls, const uint8_t* data, size_t n) {
    hsy_tls* t = tls;
    while (n > 0) {
        pthread_mutex_lock(&t->lock);
        hsy_tls_hold hold;
        hsy_tls_quiet(&hold);
        int sent = SSL_write(t->ssl, data, n > 65536 ? 65536 : (int)n);
        hsy_tls_loud(&hold);
        if (sent <= 0) hsy_tls_failed(t->ssl, sent, "write");
        pthread_mutex_unlock(&t->lock);
        if (sent <= 0) return -1;
        data += sent;
        n -= (size_t)sent;
    }
    return 0;
}

static void hsy_tls_close(void* tls) {
    hsy_tls* t = tls;
    hsy_tls_hold hold;
    hsy_tls_quiet(&hold);
    SSL_shutdown(t->ssl);
    hsy_tls_loud(&hold);
    SSL_free(t->ssl);
    SSL_CTX_free(t->ctx);
    pthread_mutex_destroy(&t->lock);
    free(t);
    ERR_clear_error();
}

/* The time limit `hsy_net_limit` gave to the reads of `s`, in seconds. */
static double hsy_tls_seconds(hsy_sock s) {
#ifdef _WIN32
    DWORD limit = 0;
#else
    struct timeval limit = {0};
#endif
    socklen_t size = sizeof limit;
    if (getsockopt(s, SOL_SOCKET, SO_RCVTIMEO, (char*)&limit, &size) != 0) return 0;
#ifdef _WIN32
    return (double)limit / 1000.0;
#else
    return (double)limit.tv_sec + (double)limit.tv_usec / 1e6;
#endif
}

/* The connection of a session whose handshake is done. */
static uint8_t* hsy_tls_connection(int64_t s, SSL_CTX* ctx, SSL* ssl) {
    /* A read gives back control once it has handled what came, rather than wait for more with
       the lock held. */
    SSL_clear_mode(ssl, SSL_MODE_AUTO_RETRY);
    hsy_tls* t = hsy_alloc(sizeof *t);
    t->ctx = ctx;
    t->ssl = ssl;
    t->sock = (hsy_sock)s;
    t->seconds = hsy_tls_seconds(t->sock);
    pthread_mutex_init(&t->lock, NULL);
    hsy_conn* c = (hsy_conn*)hsy_net_wrap(s);
    c->tls = t;
    c->tls_recv = hsy_tls_recv;
    c->tls_send = hsy_tls_send;
    c->tls_close = hsy_tls_close;
    return (uint8_t*)c;
}

static X509* hsy_tls_read_cert(const char* pem) {
    BIO* bio = BIO_new_mem_buf(pem, -1);
    X509* x = bio ? PEM_read_bio_X509(bio, NULL, NULL, NULL) : NULL;
    BIO_free(bio);
    return x;
}

static EVP_PKEY* hsy_tls_read_key(const char* pem) {
    BIO* bio = BIO_new_mem_buf(pem, -1);
    EVP_PKEY* k = bio ? PEM_read_bio_PrivateKey(bio, NULL, NULL, NULL) : NULL;
    BIO_free(bio);
    return k;
}

static bool hsy_tls_is_ip(const char* host) {
    unsigned char address[16];
    return inet_pton(AF_INET, host, address) == 1 || inet_pton(AF_INET6, host, address) == 1;
}

uint8_t* hsy_tls_wrap(int64_t s, const char* host, int32_t verify, const char* authority);
uint8_t* hsy_tls_server(const char* cert, const char* key);
uint8_t* hsy_tls_certificate(const char* name, const char* names, const char* signer_cert,
                             const char* signer_key, int32_t authority, int32_t days, int32_t rsa);
int32_t hsy_tls_check(const char* cert, const char* key);

/* Starts TLS on the connected socket `s`, for `host`; NULL on a failure, `s` closed then. */
uint8_t* hsy_tls_wrap(int64_t s, const char* host, int32_t verify, const char* authority) {
    SSL_CTX* ctx = SSL_CTX_new(TLS_client_method());
    SSL* ssl = NULL;
    if (!ctx) goto failed;
    SSL_CTX_set_min_proto_version(ctx, TLS1_2_VERSION);
#ifdef SSL_OP_IGNORE_UNEXPECTED_EOF
    /* Many servers close without telling TLS first; HTTP lengths catch a cut answer. */
    SSL_CTX_set_options(ctx, SSL_OP_IGNORE_UNEXPECTED_EOF);
#endif
    if (verify) {
        SSL_CTX_set_verify(ctx, SSL_VERIFY_PEER, NULL);
        if (authority) {
            /* Only certificates this authority signed: the system's are not looked at. */
            X509* ca = hsy_tls_read_cert(authority);
            bool added = ca && X509_STORE_add_cert(SSL_CTX_get_cert_store(ctx), ca) == 1;
            X509_free(ca);
            if (!added) goto failed;
        } else if (SSL_CTX_set_default_verify_paths(ctx) != 1) {
            goto failed;
        }
    }
    ssl = SSL_new(ctx);
    if (!ssl || SSL_set_fd(ssl, (int)s) != 1) goto failed;
    bool ip = hsy_tls_is_ip(host);
    if (!ip) SSL_set_tlsext_host_name(ssl, host);
    if (verify) {
        X509_VERIFY_PARAM* param = SSL_get0_param(ssl);
        X509_VERIFY_PARAM_set_hostflags(param, X509_CHECK_FLAG_NO_PARTIAL_WILDCARDS);
        if ((ip ? X509_VERIFY_PARAM_set1_ip_asc(param, host) : X509_VERIFY_PARAM_set1_host(param, host, 0)) != 1)
            goto failed;
    }
    hsy_tls_hold hold;
    hsy_tls_quiet(&hold);
    int done = SSL_connect(ssl);
    hsy_tls_loud(&hold);
    if (done != 1) {
        hsy_tls_failed(ssl, done, "handshake");
        SSL_free(ssl);
        SSL_CTX_free(ctx);
        hsy_sock_close((hsy_sock)s);
        return NULL;
    }
    return hsy_tls_connection(s, ctx, ssl);
failed:
    hsy_tls_failed(NULL, 0, "setup");
    if (ssl) SSL_free(ssl);
    if (ctx) SSL_CTX_free(ctx);
    hsy_sock_close((hsy_sock)s);
    return NULL;
}

/* --- server side ------------------------------------------------------------------------- */

static void hsy_tls_reason(const char* text) {
    snprintf(hsy_net_reason, sizeof hsy_net_reason, "%s", text);
    ERR_clear_error();
}

/* 0 when `cert` and `key` are a PEM certificate and the private key that goes with it. */
int32_t hsy_tls_check(const char* cert, const char* key) {
    X509* x = hsy_tls_read_cert(cert);
    EVP_PKEY* k = hsy_tls_read_key(key);
    int32_t result = 0;
    if (!x) {
        hsy_tls_reason("not a PEM certificate");
        result = -1;
    } else if (!k) {
        hsy_tls_reason("not a PEM private key");
        result = -1;
    } else if (X509_check_private_key(x, k) != 1) {
        hsy_tls_reason("the key does not go with the certificate");
        result = -1;
    }
    X509_free(x);
    EVP_PKEY_free(k);
    return result;
}

static uint8_t* hsy_tls_accept(int64_t s, uint8_t* context) {
    SSL* ssl = SSL_new((SSL_CTX*)context);
    if (!ssl || SSL_set_fd(ssl, (int)s) != 1) {
        hsy_tls_failed(NULL, 0, "setup");
        if (ssl) SSL_free(ssl);
        hsy_sock_close((hsy_sock)s);
        return NULL;
    }
    hsy_tls_hold hold;
    hsy_tls_quiet(&hold);
    int done = SSL_accept(ssl);
    hsy_tls_loud(&hold);
    if (done != 1) {
        hsy_tls_failed(ssl, done, "handshake");
        SSL_free(ssl);
        hsy_sock_close((hsy_sock)s);
        return NULL;
    }
    SSL_CTX_up_ref((SSL_CTX*)context);
    return hsy_tls_connection(s, (SSL_CTX*)context, ssl);
}

static void hsy_tls_free_context(uint8_t* context) { SSL_CTX_free((SSL_CTX*)context); }

/* A context for accepting TLS connections with `cert` and `key` (PEM); NULL on a failure. */
uint8_t* hsy_tls_server(const char* cert, const char* key) {
    if (hsy_tls_check(cert, key) != 0) return NULL;
    SSL_CTX* ctx = SSL_CTX_new(TLS_server_method());
    X509* x = hsy_tls_read_cert(cert);
    EVP_PKEY* k = hsy_tls_read_key(key);
    bool ok = ctx && x && k && SSL_CTX_set_min_proto_version(ctx, TLS1_2_VERSION) == 1 &&
              SSL_CTX_use_certificate(ctx, x) == 1 && SSL_CTX_use_PrivateKey(ctx, k) == 1;
    X509_free(x);
    EVP_PKEY_free(k);
    if (!ok) {
        hsy_tls_failed(NULL, 0, "setup");
        SSL_CTX_free(ctx);
        return NULL;
    }
    hsy_tls_accept_hook = hsy_tls_accept;
    hsy_tls_free_hook = hsy_tls_free_context;
    return (uint8_t*)ctx;
}

static bool hsy_tls_extend(X509* x, X509* issuer, int nid, const char* value) {
    X509V3_CTX v3;
    X509V3_set_ctx_nodb(&v3);
    X509V3_set_ctx(&v3, issuer, x, NULL, NULL, 0);
    X509_EXTENSION* ext = X509V3_EXT_conf_nid(NULL, &v3, nid, value);
    if (!ext) return false;
    bool ok = X509_add_ext(x, ext, -1) == 1;
    X509_EXTENSION_free(ext);
    return ok;
}

/* Adds one name of `n` bytes to a subjectAltName list, as an IP address or a DNS name. */
static bool hsy_tls_add_alt(char* out, const char* one, size_t n) {
    char name[256];
    if (n == 0) return true;
    if (n >= sizeof name) return false;
    memcpy(name, one, n);
    name[n] = 0;
    if (out[0]) strcat(out, ",");
    strcat(out, hsy_tls_is_ip(name) ? "IP:" : "DNS:");
    strcat(out, name);
    return true;
}

/* The subjectAltName of a server certificate: `name`, then each line of `names`. */
static char* hsy_tls_alt_names(const char* name, const char* names) {
    char* out = malloc(strlen(name) * 2 + strlen(names) * 6 + 16);
    if (!out) return NULL;
    out[0] = 0;
    bool ok = hsy_tls_add_alt(out, name, strlen(name));
    const char* start = names;
    while (ok && *start) {
        const char* end = strchr(start, '\n');
        if (!end) end = start + strlen(start);
        ok = hsy_tls_add_alt(out, start, (size_t)(end - start));
        start = *end ? end + 1 : end;
    }
    if (!ok) {
        free(out);
        return NULL;
    }
    return out;
}

/* A new certificate for `name` (and the other `names`, one per line) with its own new key, as
   PEM text: the certificate, then the key. Signed by `signer_cert`/`signer_key`, or by itself
   when they are NULL. NULL on a failure, with the reason kept. */
uint8_t* hsy_tls_certificate(const char* name, const char* names, const char* signer_cert,
                             const char* signer_key, int32_t authority, int32_t days, int32_t rsa) {
    EVP_PKEY* key = rsa ? EVP_RSA_gen(3072) : EVP_EC_gen("P-256");
    X509* x = X509_new();
    X509* issuer = NULL;
    EVP_PKEY* issuer_key = NULL;
    BIGNUM* serial = BN_new();
    BIO* out = NULL;
    char* alt = NULL;
    uint8_t* text = NULL;
    const char* reason = NULL;
    if (!key || !x || !serial) goto done;
    if (signer_cert) {
        if (hsy_tls_check(signer_cert, signer_key) != 0) {
            reason = "the signer is not a certificate and its key";
            goto done;
        }
        issuer = hsy_tls_read_cert(signer_cert);
        issuer_key = hsy_tls_read_key(signer_key);
        if (X509_check_ca(issuer) == 0) {
            reason = "the signer is not an authority: make it with authority=True";
            goto done;
        }
    }
    X509_set_version(x, 2);
    if (BN_rand(serial, 127, BN_RAND_TOP_ANY, BN_RAND_BOTTOM_ANY) != 1) goto done;
    ASN1_INTEGER* number = BN_to_ASN1_INTEGER(serial, NULL);
    bool numbered = number && X509_set_serialNumber(x, number) == 1;
    ASN1_INTEGER_free(number);
    if (!numbered) goto done;
    /* A few minutes back, for clocks that are a little behind. */
    X509_gmtime_adj(X509_getm_notBefore(x), -300);
    X509_gmtime_adj(X509_getm_notAfter(x), (long)days * 86400);
    X509_set_pubkey(x, key);
    /* Built apart and set: OpenSSL 4 gives a certificate's own name as const. */
    X509_NAME* subject = X509_NAME_new();
    bool named = subject &&
                 X509_NAME_add_entry_by_txt(subject, "CN", MBSTRING_UTF8, (const unsigned char*)name, -1, -1, 0) == 1 &&
                 X509_set_subject_name(x, subject) == 1 &&
                 X509_set_issuer_name(x, issuer ? X509_get_subject_name(issuer) : subject) == 1;
    X509_NAME_free(subject);
    if (!named) goto done;
    X509* signing = issuer ? issuer : x;
    bool ok = hsy_tls_extend(x, signing, NID_subject_key_identifier, "hash") &&
              hsy_tls_extend(x, signing, NID_authority_key_identifier, "keyid:always");
    if (authority) {
        ok = ok && hsy_tls_extend(x, signing, NID_basic_constraints, "critical,CA:TRUE") &&
             hsy_tls_extend(x, signing, NID_key_usage, "critical,keyCertSign,cRLSign,digitalSignature");
    } else {
        alt = hsy_tls_alt_names(name, names);
        ok = ok && alt && hsy_tls_extend(x, signing, NID_basic_constraints, "critical,CA:FALSE") &&
             hsy_tls_extend(x, signing, NID_key_usage, rsa ? "critical,digitalSignature,keyEncipherment" : "critical,digitalSignature") &&
             hsy_tls_extend(x, signing, NID_ext_key_usage, "serverAuth,clientAuth") &&
             hsy_tls_extend(x, signing, NID_subject_alt_name, alt);
    }
    if (!ok || X509_sign(x, issuer_key ? issuer_key : key, EVP_sha256()) == 0) goto done;
    out = BIO_new(BIO_s_mem());
    if (!out || PEM_write_bio_X509(out, x) != 1 || PEM_write_bio_PrivateKey(out, key, NULL, NULL, 0, NULL, NULL) != 1)
        goto done;
    char* data = NULL;
    long n = BIO_get_mem_data(out, &data);
    text = malloc((size_t)n + 1);
    if (text) {
        memcpy(text, data, (size_t)n);
        text[n] = 0;
    }
done:
    if (!text) {
        if (reason) hsy_tls_reason(reason);
        else hsy_tls_failed(NULL, 0, "certificate");
    }
    free(alt);
    BIO_free(out);
    BN_free(serial);
    X509_free(x);
    X509_free(issuer);
    EVP_PKEY_free(issuer_key);
    EVP_PKEY_free(key);
    return text;
}

