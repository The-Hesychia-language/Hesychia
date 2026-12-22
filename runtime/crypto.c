#include <openssl/evp.h>
#include <openssl/hmac.h>

/* The digest of `crypto.Algo`, in the order of its variants. */
static const EVP_MD* hsy_crypto_md(int32_t algo) {
    switch (algo) {
        case 0: return EVP_sha256();
        case 1: return EVP_sha384();
        case 2: return EVP_sha512();
        case 3: return EVP_blake2b512();
        default: return NULL;
    }
}

/* A hash fed in parts, for `crypto.hash` and `crypto.hash_file`; NULL when OpenSSL refuses. */
void* hsy_crypto_hash_new(int32_t algo);
void* hsy_crypto_hash_new(int32_t algo) {
    const EVP_MD* md = hsy_crypto_md(algo);
    EVP_MD_CTX* ctx = md ? EVP_MD_CTX_new() : NULL;
    if (ctx && EVP_DigestInit_ex(ctx, md, NULL) != 1) {
        EVP_MD_CTX_free(ctx);
        ctx = NULL;
    }
    return ctx;
}

int32_t hsy_crypto_hash_update(void* ctx, const uint8_t* data, size_t n);
int32_t hsy_crypto_hash_update(void* ctx, const uint8_t* data, size_t n) {
    return EVP_DigestUpdate(ctx, data, n) == 1;
}

/* Writes the digest to `out` (64 bytes at least), releases `ctx`, and gives the digest's length;
   0 when it fails. */
size_t hsy_crypto_hash_finish(void* ctx, uint8_t* out);
size_t hsy_crypto_hash_finish(void* ctx, uint8_t* out) {
    unsigned int n = 0;
    int ok = EVP_DigestFinal_ex(ctx, out, &n) == 1;
    EVP_MD_CTX_free(ctx);
    return ok ? n : 0;
}

void hsy_crypto_hash_free(void* ctx);
void hsy_crypto_hash_free(void* ctx) {
    EVP_MD_CTX_free(ctx);
}

/* HMAC of `data` under `key` into `out` (64 bytes at least); its length, 0 when it fails. */
size_t hsy_crypto_hmac(int32_t algo, const uint8_t* key, size_t key_len, const uint8_t* data, size_t n, uint8_t* out);
size_t hsy_crypto_hmac(int32_t algo, const uint8_t* key, size_t key_len, const uint8_t* data, size_t n, uint8_t* out) {
    const EVP_MD* md = hsy_crypto_md(algo);
    unsigned int len = 0;
    if (!md || key_len > 0x7fffffff) return 0;
    if (!HMAC(md, key, (int)key_len, data, n, out, &len)) return 0;
    return len;
}
