#include <openssl/bn.h>
#include <openssl/core_names.h>
#include <openssl/ec.h>
#include <openssl/evp.h>
#include <openssl/hmac.h>
#include <openssl/obj_mac.h>
#include <openssl/param_build.h>
#include <openssl/rand.h>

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

/* Signatures on a curve of 256 bits. A private key and the parts of a signature are numbers of 32
   bytes, a public key is a point of 65: 4, then `x` and `y`. */
#define HSY_POINT 65

/* The curve of `crypto.Curve`, in the order of its variants. */
static EC_GROUP* hsy_crypto_curve(int32_t curve) {
    return curve == 0 ? EC_GROUP_new_by_curve_name(NID_secp256k1) : NULL;
}

/* The private key in `key`, NULL unless it is from 1 to the order of the curve less one. */
static BIGNUM* hsy_crypto_private(const EC_GROUP* group, const uint8_t* key) {
    BIGNUM* d = BN_secure_new();
    if (d && BN_bin2bn(key, 32, d) && !BN_is_zero(d) && BN_cmp(d, EC_GROUP_get0_order(group)) < 0) {
        BN_set_flags(d, BN_FLG_CONSTTIME);
        return d;
    }
    BN_clear_free(d);
    return NULL;
}

/* Writes the public key of `d` to `out`. */
static bool hsy_crypto_public_of(const EC_GROUP* group, const BIGNUM* d, uint8_t* out, BN_CTX* ctx) {
    EC_POINT* q = EC_POINT_new(group);
    bool ok = q && EC_POINT_mul(group, q, d, NULL, NULL, ctx) == 1
        && EC_POINT_point2oct(group, q, POINT_CONVERSION_UNCOMPRESSED, out, HSY_POINT, ctx) == HSY_POINT;
    EC_POINT_free(q);
    return ok;
}

/* The key OpenSSL signs with, or checks with when `d` is NULL. */
static EVP_PKEY* hsy_crypto_pkey(const EC_GROUP* group, const BIGNUM* d, const uint8_t* point, size_t n) {
    EVP_PKEY* key = NULL;
    OSSL_PARAM* params = NULL;
    OSSL_PARAM_BLD* list = OSSL_PARAM_BLD_new();
    EVP_PKEY_CTX* ctx = EVP_PKEY_CTX_new_from_name(NULL, "EC", NULL);
    bool ok = list && ctx
        && OSSL_PARAM_BLD_push_utf8_string(list, OSSL_PKEY_PARAM_GROUP_NAME, OBJ_nid2sn(EC_GROUP_get_curve_name(group)), 0) == 1
        && OSSL_PARAM_BLD_push_octet_string(list, OSSL_PKEY_PARAM_PUB_KEY, point, n) == 1
        && (!d || OSSL_PARAM_BLD_push_BN(list, OSSL_PKEY_PARAM_PRIV_KEY, d) == 1)
        && (params = OSSL_PARAM_BLD_to_param(list)) != NULL
        && EVP_PKEY_fromdata_init(ctx) == 1;
    if (ok && EVP_PKEY_fromdata(ctx, &key, d ? EVP_PKEY_KEYPAIR : EVP_PKEY_PUBLIC_KEY, params) != 1) key = NULL;
    OSSL_PARAM_free(params);
    OSSL_PARAM_BLD_free(list);
    EVP_PKEY_CTX_free(ctx);
    return key;
}

/* A new private key into `out`; 0 when OpenSSL fails. */
int32_t hsy_crypto_new_key(int32_t curve, uint8_t* out);
int32_t hsy_crypto_new_key(int32_t curve, uint8_t* out) {
    EC_GROUP* group = hsy_crypto_curve(curve);
    BIGNUM* d = BN_secure_new();
    bool ok = group && d;
    do {
        ok = ok && BN_priv_rand_range(d, EC_GROUP_get0_order(group)) == 1;
    } while (ok && BN_is_zero(d));
    ok = ok && BN_bn2binpad(d, out, 32) == 32;
    BN_clear_free(d);
    EC_GROUP_free(group);
    return ok;
}

/* The public key of `key` into `out`; 0 when `key` is not a private key, -1 when OpenSSL fails. */
int32_t hsy_crypto_public_key(int32_t curve, const uint8_t* key, uint8_t* out);
int32_t hsy_crypto_public_key(int32_t curve, const uint8_t* key, uint8_t* out) {
    int32_t result = -1;
    EC_GROUP* group = hsy_crypto_curve(curve);
    BN_CTX* ctx = BN_CTX_secure_new();
    if (group && ctx) {
        BIGNUM* d = hsy_crypto_private(group, key);
        result = !d ? 0 : hsy_crypto_public_of(group, d, out, ctx) ? 1 : -1;
        BN_clear_free(d);
    }
    BN_CTX_free(ctx);
    EC_GROUP_free(group);
    return result;
}

/* Which of the points that share `r` the signature was made with, to find the public key again
   from it: 1 when its `y` is odd, and 2 more when its `x` went past the order. It is the point
   a check computes, (digest * G + r * Q) / s. -1 when OpenSSL fails. */
static int32_t hsy_crypto_recovery(const EC_GROUP* group, const uint8_t* digest, const uint8_t* point,
                                   const BIGNUM* r, const BIGNUM* s, BN_CTX* ctx) {
    int32_t result = -1;
    const BIGNUM* order = EC_GROUP_get0_order(group);
    EC_POINT* q = EC_POINT_new(group);
    EC_POINT* p = EC_POINT_new(group);
    BN_CTX_start(ctx);
    BIGNUM* e = BN_CTX_get(ctx);
    BIGNUM* inverse = BN_CTX_get(ctx);
    BIGNUM* u = BN_CTX_get(ctx);
    BIGNUM* v = BN_CTX_get(ctx);
    BIGNUM* x = BN_CTX_get(ctx);
    BIGNUM* y = BN_CTX_get(ctx);
    if (q && p && y && BN_bin2bn(digest, 32, e) && BN_mod_inverse(inverse, s, order, ctx)
        && BN_mod_mul(u, e, inverse, order, ctx) == 1 && BN_mod_mul(v, r, inverse, order, ctx) == 1
        && EC_POINT_oct2point(group, q, point, HSY_POINT, ctx) == 1
        && EC_POINT_mul(group, p, u, q, v, ctx) == 1
        && EC_POINT_get_affine_coordinates(group, p, x, y, ctx) == 1) {
        result = (BN_is_odd(y) ? 1 : 0) + (BN_cmp(x, order) >= 0 ? 2 : 0);
    }
    BN_CTX_end(ctx);
    EC_POINT_free(p);
    EC_POINT_free(q);
    return result;
}

/* The signature of `digest` by `pkey`, NULL when OpenSSL fails. */
static ECDSA_SIG* hsy_crypto_signature(EVP_PKEY* pkey, const uint8_t* digest) {
    uint8_t der[80];
    size_t n = sizeof der;
    const uint8_t* at = der;
    ECDSA_SIG* sig = NULL;
    EVP_PKEY_CTX* ctx = EVP_PKEY_CTX_new(pkey, NULL);
    if (ctx && EVP_PKEY_sign_init(ctx) == 1 && EVP_PKEY_sign(ctx, der, &n, digest, 32) == 1) {
        sig = d2i_ECDSA_SIG(NULL, &at, (long)n);
    }
    EVP_PKEY_CTX_free(ctx);
    return sig;
}

/* Signs `digest`, 32 bytes: `r` then `s` into `out`, and the recovery number in `recovery`. Of
   the two values of `s` that hold, the lower is kept, as the chains ask, so that nobody can make a
   second signature from the first. 0 when `key` is not a private key, -1 when OpenSSL fails. */
int32_t hsy_crypto_sign(int32_t curve, const uint8_t* key, const uint8_t* digest, uint8_t* out, uint8_t* recovery);
int32_t hsy_crypto_sign(int32_t curve, const uint8_t* key, const uint8_t* digest, uint8_t* out, uint8_t* recovery) {
    int32_t result = -1;
    uint8_t point[HSY_POINT];
    EC_GROUP* group = hsy_crypto_curve(curve);
    BN_CTX* ctx = BN_CTX_secure_new();
    BIGNUM* d = group ? hsy_crypto_private(group, key) : NULL;
    if (group && ctx && !d) result = 0;
    if (ctx && d && hsy_crypto_public_of(group, d, point, ctx)) {
        EVP_PKEY* pkey = hsy_crypto_pkey(group, d, point, HSY_POINT);
        ECDSA_SIG* sig = pkey ? hsy_crypto_signature(pkey, digest) : NULL;
        BIGNUM* s = sig ? BN_dup(ECDSA_SIG_get0_s(sig)) : NULL;
        BIGNUM* half = BN_new();
        if (s && half && BN_rshift1(half, EC_GROUP_get0_order(group)) == 1
            && (BN_cmp(s, half) <= 0 || BN_sub(s, EC_GROUP_get0_order(group), s) == 1)) {
            const BIGNUM* r = ECDSA_SIG_get0_r(sig);
            int32_t which = hsy_crypto_recovery(group, digest, point, r, s, ctx);
            if (which >= 0 && BN_bn2binpad(r, out, 32) == 32 && BN_bn2binpad(s, out + 32, 32) == 32) {
                *recovery = (uint8_t)which;
                result = 1;
            }
        }
        BN_free(half);
        BN_free(s);
        ECDSA_SIG_free(sig);
        EVP_PKEY_free(pkey);
    }
    BN_clear_free(d);
    BN_CTX_free(ctx);
    EC_GROUP_free(group);
    return result;
}

/* Whether `signature`, `r` then `s`, is one of `digest` by the holder of the public key `point`. */
int32_t hsy_crypto_verify(int32_t curve, const uint8_t* point, size_t point_len, const uint8_t* digest, const uint8_t* signature);
int32_t hsy_crypto_verify(int32_t curve, const uint8_t* point, size_t point_len, const uint8_t* digest, const uint8_t* signature) {
    int32_t result = 0;
    uint8_t* der = NULL;
    EC_GROUP* group = hsy_crypto_curve(curve);
    EVP_PKEY* pkey = group ? hsy_crypto_pkey(group, NULL, point, point_len) : NULL;
    EVP_PKEY_CTX* ctx = pkey ? EVP_PKEY_CTX_new(pkey, NULL) : NULL;
    ECDSA_SIG* sig = ECDSA_SIG_new();
    BIGNUM* r = BN_bin2bn(signature, 32, NULL);
    BIGNUM* s = BN_bin2bn(signature + 32, 32, NULL);
    if (sig && r && s && ECDSA_SIG_set0(sig, r, s) == 1) {
        r = s = NULL;
        int n = i2d_ECDSA_SIG(sig, &der);
        if (ctx && n > 0 && EVP_PKEY_verify_init(ctx) == 1) {
            result = EVP_PKEY_verify(ctx, der, (size_t)n, digest, 32) == 1;
        }
    }
    OPENSSL_free(der);
    BN_free(r);
    BN_free(s);
    ECDSA_SIG_free(sig);
    EVP_PKEY_CTX_free(ctx);
    EVP_PKEY_free(pkey);
    EC_GROUP_free(group);
    return result;
}

/* Encryption that also proves the data untouched. `out` holds the nonce, 12 random bytes, then as
   many bytes as `data`, then the tag, 16 bytes. */
#define HSY_NONCE 12
#define HSY_TAG 16

/* The cipher of `crypto.Cipher`, in the order of its variants; both take a key of 32 bytes. */
static const EVP_CIPHER* hsy_crypto_cipher(int32_t cipher) {
    return cipher == 0 ? EVP_aes_256_gcm() : EVP_chacha20_poly1305();
}

/* `n` bytes through `ctx`, in parts: OpenSSL counts them in an `int`. */
static bool hsy_crypto_through(EVP_CIPHER_CTX* ctx, uint8_t* out, const uint8_t* in, size_t n) {
    while (n > 0) {
        int part = n > (1 << 30) ? 1 << 30 : (int)n, written = 0;
        if (EVP_CipherUpdate(ctx, out, &written, in, part) != 1 || written != part) return false;
        out += part;
        in += part;
        n -= (size_t)part;
    }
    return true;
}

int32_t hsy_crypto_encrypt(int32_t cipher, const uint8_t* key, const uint8_t* data, size_t n, uint8_t* out);
int32_t hsy_crypto_encrypt(int32_t cipher, const uint8_t* key, const uint8_t* data, size_t n, uint8_t* out) {
    EVP_CIPHER_CTX* ctx = EVP_CIPHER_CTX_new();
    uint8_t rest[EVP_MAX_BLOCK_LENGTH];
    int last = 0;
    bool ok = ctx && RAND_bytes(out, HSY_NONCE) == 1
        && EVP_CipherInit_ex(ctx, hsy_crypto_cipher(cipher), NULL, key, out, 1) == 1
        && hsy_crypto_through(ctx, out + HSY_NONCE, data, n)
        && EVP_CipherFinal_ex(ctx, rest, &last) == 1 && last == 0
        && EVP_CIPHER_CTX_ctrl(ctx, EVP_CTRL_AEAD_GET_TAG, HSY_TAG, out + HSY_NONCE + n) == 1;
    EVP_CIPHER_CTX_free(ctx);
    return ok;
}

/* The reverse, `n` counting the bytes without the nonce and the tag; 0, `out` full of zeros,
   when the tag does not hold. */
int32_t hsy_crypto_decrypt(int32_t cipher, const uint8_t* key, const uint8_t* sealed, size_t n, uint8_t* out);
int32_t hsy_crypto_decrypt(int32_t cipher, const uint8_t* key, const uint8_t* sealed, size_t n, uint8_t* out) {
    EVP_CIPHER_CTX* ctx = EVP_CIPHER_CTX_new();
    uint8_t rest[EVP_MAX_BLOCK_LENGTH], tag[HSY_TAG];
    int last = 0;
    memcpy(tag, sealed + HSY_NONCE + n, HSY_TAG);
    bool ok = ctx && EVP_CipherInit_ex(ctx, hsy_crypto_cipher(cipher), NULL, key, sealed, 0) == 1
        && EVP_CIPHER_CTX_ctrl(ctx, EVP_CTRL_AEAD_SET_TAG, HSY_TAG, tag) == 1
        && hsy_crypto_through(ctx, out, sealed + HSY_NONCE, n)
        && EVP_CipherFinal_ex(ctx, rest, &last) == 1 && last == 0;
    EVP_CIPHER_CTX_free(ctx);
    if (!ok) OPENSSL_cleanse(out, n);
    return ok;
}

/* Bytes for a key, from OpenSSL's generator of secrets. */
int32_t hsy_crypto_random(uint8_t* out, size_t n);
int32_t hsy_crypto_random(uint8_t* out, size_t n) { return RAND_priv_bytes(out, (int)n) == 1; }

/* Ed25519: keys of 32 bytes, signatures of 64, of data of any length. 0 when OpenSSL fails. */
int32_t hsy_crypto_ed25519_public(const uint8_t* key, uint8_t* out);
int32_t hsy_crypto_ed25519_public(const uint8_t* key, uint8_t* out) {
    EVP_PKEY* pkey = EVP_PKEY_new_raw_private_key(EVP_PKEY_ED25519, NULL, key, 32);
    size_t n = 32;
    int ok = pkey && EVP_PKEY_get_raw_public_key(pkey, out, &n) == 1 && n == 32;
    EVP_PKEY_free(pkey);
    return ok;
}

int32_t hsy_crypto_ed25519_sign(const uint8_t* key, const uint8_t* data, size_t n, uint8_t* out);
int32_t hsy_crypto_ed25519_sign(const uint8_t* key, const uint8_t* data, size_t n, uint8_t* out) {
    EVP_PKEY* pkey = EVP_PKEY_new_raw_private_key(EVP_PKEY_ED25519, NULL, key, 32);
    EVP_MD_CTX* ctx = EVP_MD_CTX_new();
    size_t length = 64;
    int ok = pkey && ctx && EVP_DigestSignInit(ctx, NULL, NULL, NULL, pkey) == 1
        && EVP_DigestSign(ctx, out, &length, data, n) == 1 && length == 64;
    EVP_MD_CTX_free(ctx);
    EVP_PKEY_free(pkey);
    return ok;
}

int32_t hsy_crypto_ed25519_verify(const uint8_t* point, const uint8_t* data, size_t n, const uint8_t* signature);
int32_t hsy_crypto_ed25519_verify(const uint8_t* point, const uint8_t* data, size_t n, const uint8_t* signature) {
    EVP_PKEY* pkey = EVP_PKEY_new_raw_public_key(EVP_PKEY_ED25519, NULL, point, 32);
    EVP_MD_CTX* ctx = EVP_MD_CTX_new();
    int ok = pkey && ctx && EVP_DigestVerifyInit(ctx, NULL, NULL, NULL, pkey) == 1
        && EVP_DigestVerify(ctx, signature, 64, data, n) == 1;
    EVP_MD_CTX_free(ctx);
    EVP_PKEY_free(pkey);
    return ok;
}
