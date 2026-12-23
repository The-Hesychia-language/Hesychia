/* `ai.kernels`: the products of quantized rows by inputs of 16-bit integers, and 16-bit floats
   read as floats, with the wide instructions the processor turns out to have when the program
   runs: AVX2 on x86-64, the dot products of ARMv8.2 on AArch64 (every Mac with Apple's chips).
   `hsy_dots_ready` tells whether they are there; without them, the kernels written in Hesychia
   do the same work. Sums are exact, in 32-bit integers: 32 numbers below 2^14 by 8-bit weights. */
#if (defined(__x86_64__) || defined(_M_X64)) && defined(__GNUC__)
#define HSY_DOTS_AVX2
#include <immintrin.h>
#define HSY_DOTS __attribute__((target("avx2,fma,f16c")))
#elif defined(__aarch64__) && defined(__GNUC__) && !defined(__AARCH64EB__)
#define HSY_DOTS_NEON
#include <arm_neon.h>
#if defined(__ARM_FEATURE_DOTPROD)
#define HSY_DOTS
#elif defined(__clang__)
#define HSY_DOTS __attribute__((target("dotprod")))
#else
#define HSY_DOTS __attribute__((target("+dotprod")))
#endif
#if defined(__linux__)
#include <sys/auxv.h>
#elif defined(_WIN32)
#include <windows.h>
#endif
#endif

/* The types of row, as `ai.kernels` numbers them. */
enum { HSY_DOTS_Q4_K, HSY_DOTS_Q6_K, HSY_DOTS_Q8_0, HSY_DOTS_Q4_0 };

int32_t hsy_dots_ready(void);
void hsy_dots_lay(float* x, size_t n, int16_t* values, float* scales, float* sums);
void hsy_dots_row(int32_t type, uint8_t* row, int16_t* values, float* scales, float* sums, size_t n, size_t count, float* out);
float hsy_dots_half(float* a, uint16_t* b, size_t n);
void hsy_dots_add_half(float* out, uint16_t* x, float w, size_t n);

#if defined(HSY_DOTS_AVX2) || defined(HSY_DOTS_NEON)
/* A 16-bit float of a block, as a float. Compiled as the kernels are, as all they call: mixing
   old and new encodings of the wide registers stalls Intel's processors. */
HSY_DOTS static inline float hsy_dots_float(const uint8_t* p) {
    uint16_t half = (uint16_t)(p[0] | p[1] << 8);
#if defined(HSY_DOTS_AVX2)
    return _cvtsh_ss(half);
#else
    return vgetq_lane_f32(vcvt_f32_f16(vreinterpret_f16_u16(vdup_n_u16(half))), 0);
#endif
}

/* The most numbers of a row multiplied at once, whole blocks of every type. */
enum { HSY_DOTS_PART = 4096 };

/* What a part of a row says before its weights: a scale per 32 weights (per 16
   for Q6_K), and Q4_K's minimums. Read once for all inputs. */
typedef struct {
    float scales[HSY_DOTS_PART / 16];
    float least[HSY_DOTS_PART / 32];
} hsy_dots_head;

HSY_DOTS static void hsy_dots_read(int32_t type, const uint8_t* block, size_t n, hsy_dots_head* h) {
    float* scales = h->scales;
    float* least = h->least;
    if (type == HSY_DOTS_Q4_K) {
        for (size_t b = 0; b < n / 256; b++, block += 144, scales += 8, least += 8) {
            float d = hsy_dots_float(block), m = hsy_dots_float(block + 2);
            const uint8_t* q = block + 4;
            for (size_t j = 0; j < 4; j++) {
                scales[j] = d * (float)(q[j] & 63);
                least[j] = m * (float)(q[j + 4] & 63);
                scales[j + 4] = d * (float)((q[j + 8] & 15) | (q[j] >> 6) << 4);
                least[j + 4] = m * (float)((q[j + 8] >> 4) | (q[j + 4] >> 6) << 4);
            }
        }
    } else if (type == HSY_DOTS_Q6_K) {
        for (size_t b = 0; b < n / 256; b++, block += 210, scales += 16) {
            float d = hsy_dots_float(block + 208);
            for (size_t j = 0; j < 16; j++) scales[j] = d * (float)(int8_t)block[192 + j];
        }
    } else {
        size_t bytes = type == HSY_DOTS_Q8_0 ? 34 : 18;
        for (size_t b = 0; b < n / 32; b++) scales[b] = hsy_dots_float(block + b * bytes);
    }
}
#endif

#if defined(HSY_DOTS_AVX2)
int32_t hsy_dots_ready(void) {
    /* Every processor with AVX2 has F16C. */
    return __builtin_cpu_supports("avx2") && __builtin_cpu_supports("fma");
}

/* Eight floats as integers, the halfway ones away from zero. */
HSY_DOTS static inline __m256i hsy_dots_round(__m256 x) {
    __m256 whole = _mm256_round_ps(x, _MM_FROUND_TO_ZERO | _MM_FROUND_NO_EXC);
    __m256 sign = _mm256_set1_ps(-0.0f);
    __m256 rest = _mm256_andnot_ps(sign, _mm256_sub_ps(x, whole));
    __m256 one = _mm256_or_ps(_mm256_and_ps(sign, x), _mm256_set1_ps(1.0f));
    __m256 above = _mm256_cmp_ps(rest, _mm256_set1_ps(0.5f), _CMP_GE_OQ);
    return _mm256_cvttps_epi32(_mm256_add_ps(whole, _mm256_and_ps(above, one)));
}

HSY_DOTS static inline float hsy_dots_total(__m256 v) {
    __m128 four = _mm_add_ps(_mm256_castps256_ps128(v), _mm256_extractf128_ps(v, 1));
    __m128 two = _mm_add_ps(four, _mm_movehl_ps(four, four));
    return _mm_cvtss_f32(_mm_add_ss(two, _mm_shuffle_ps(two, two, 1)));
}

/* `n` floats as 16-bit integers, 32 to a scale: the 16 at even places, then the 16 at odd
   places, so that a shift of 16-bit lanes brings down the bytes that meet them. */
HSY_DOTS void hsy_dots_lay(float* x, size_t n, int16_t* values, float* scales, float* sums) {
    __m256 sign = _mm256_set1_ps(-0.0f);
    for (size_t part = 0; part < n; part += 32, x += 32, values += 32) {
        __m256 v[4], top = _mm256_setzero_ps(), sum = _mm256_setzero_ps();
        for (size_t i = 0; i < 4; i++) {
            v[i] = _mm256_loadu_ps(x + 8 * i);
            top = _mm256_max_ps(top, _mm256_andnot_ps(sign, v[i]));
            sum = _mm256_add_ps(sum, v[i]);
        }
        float tops[8], most = 0.0f;
        _mm256_storeu_ps(tops, top);
        for (size_t i = 0; i < 8; i++) if (tops[i] > most) most = tops[i];
        scales[part / 32] = most / 16383.0f;
        sums[part / 32] = hsy_dots_total(sum);
        __m256 inverse = _mm256_set1_ps(most > 0.0f ? 16383.0f / most : 0.0f);
        __m256i w[4];
        for (size_t i = 0; i < 4; i++) w[i] = hsy_dots_round(_mm256_mul_ps(v[i], inverse));
        __m256i a = _mm256_permute4x64_epi64(_mm256_packs_epi32(w[0], w[1]), 0xD8);
        __m256i b = _mm256_permute4x64_epi64(_mm256_packs_epi32(w[2], w[3]), 0xD8);
        __m256i even = _mm256_packs_epi32(_mm256_srai_epi32(_mm256_slli_epi32(a, 16), 16), _mm256_srai_epi32(_mm256_slli_epi32(b, 16), 16));
        __m256i odd = _mm256_packs_epi32(_mm256_srai_epi32(a, 16), _mm256_srai_epi32(b, 16));
        _mm256_storeu_si256((__m256i*)(void*)values, _mm256_permute4x64_epi64(even, 0xD8));
        _mm256_storeu_si256((__m256i*)(void*)(values + 16), _mm256_permute4x64_epi64(odd, 0xD8));
    }
}

/* 32 weights, the even ones and the odd ones in 16-bit lanes, by 32 inputs: eight sums, those
   of the first 16 weights in the low half. */
HSY_DOTS static inline __m256 hsy_dots_32(__m256i even, __m256i odd, const int16_t* x) {
    __m256i a = _mm256_madd_epi16(even, _mm256_loadu_si256((const __m256i*)(const void*)x));
    __m256i b = _mm256_madd_epi16(odd, _mm256_loadu_si256((const __m256i*)(const void*)(x + 16)));
    return _mm256_cvtepi32_ps(_mm256_add_epi32(a, b));
}

HSY_DOTS static float hsy_dots_q4_k(const uint8_t* block, const hsy_dots_head* h, const int16_t* x, const float* scales, const float* sums, size_t n) {
    __m256i nibble = _mm256_set1_epi16(15);
    __m256 acc = _mm256_setzero_ps(), more = _mm256_setzero_ps(), minimums = _mm256_setzero_ps();
    for (size_t p = 0; p < n / 32; p += 8, block += 144) {
        float both[8];
        _mm256_storeu_ps(both, _mm256_mul_ps(_mm256_loadu_ps(h->scales + p), _mm256_loadu_ps(scales + p)));
        minimums = _mm256_fmadd_ps(_mm256_loadu_ps(h->least + p), _mm256_loadu_ps(sums + p), minimums);
        for (size_t j = 0; j < 4; j++, x += 64) {
            __m256i w = _mm256_loadu_si256((const __m256i*)(const void*)(block + 16 + 32 * j));
            __m256 low = hsy_dots_32(_mm256_and_si256(w, nibble), _mm256_and_si256(_mm256_srli_epi16(w, 8), nibble), x);
            __m256 high = hsy_dots_32(_mm256_and_si256(_mm256_srli_epi16(w, 4), nibble), _mm256_srli_epi16(w, 12), x + 32);
            acc = _mm256_fmadd_ps(low, _mm256_broadcast_ss(both + 2 * j), acc);
            more = _mm256_fmadd_ps(high, _mm256_broadcast_ss(both + 2 * j + 1), more);
        }
    }
    return hsy_dots_total(_mm256_sub_ps(_mm256_add_ps(acc, more), minimums));
}

/* Six bits from the low half of each byte of `w` and two bits of `h`, centred on 0, by `x`. */
HSY_DOTS static inline __m256 hsy_dots_six(__m256i w, __m256i h, const int16_t* x) {
    __m256i nibble = _mm256_set1_epi16(15), two = _mm256_set1_epi16(3), offset = _mm256_set1_epi16(32);
    __m256i even = _mm256_or_si256(_mm256_and_si256(w, nibble), _mm256_slli_epi16(_mm256_and_si256(h, two), 4));
    __m256i odd = _mm256_or_si256(_mm256_and_si256(_mm256_srli_epi16(w, 8), nibble), _mm256_slli_epi16(_mm256_and_si256(_mm256_srli_epi16(h, 8), two), 4));
    return hsy_dots_32(_mm256_sub_epi16(even, offset), _mm256_sub_epi16(odd, offset), x);
}

HSY_DOTS static float hsy_dots_q6_k(const uint8_t* block, const hsy_dots_head* head, const int16_t* x, const float* scales, size_t n) {
    __m256 acc = _mm256_setzero_ps();
    const float* sc = head->scales;
    for (size_t b = 0; b < n / 256; b++, block += 210) {
        for (size_t half = 0; half < 2; half++, x += 128, scales += 4, sc += 8) {
            __m256i a = _mm256_loadu_si256((const __m256i*)(const void*)(block + 64 * half));
            __m256i c = _mm256_loadu_si256((const __m256i*)(const void*)(block + 64 * half + 32));
            __m256i h = _mm256_loadu_si256((const __m256i*)(const void*)(block + 128 + 32 * half));
            __m256 s[4] = {hsy_dots_six(a, h, x), hsy_dots_six(c, _mm256_srli_epi16(h, 2), x + 32),
                hsy_dots_six(_mm256_srli_epi16(a, 4), _mm256_srli_epi16(h, 4), x + 64), hsy_dots_six(_mm256_srli_epi16(c, 4), _mm256_srli_epi16(h, 6), x + 96)};
            for (size_t i = 0; i < 4; i++) {
                __m256 scale = _mm256_insertf128_ps(_mm256_broadcast_ss(sc + 2 * i), _mm_broadcast_ss(sc + 2 * i + 1), 1);
                acc = _mm256_fmadd_ps(_mm256_mul_ps(s[i], _mm256_broadcast_ss(scales + i)), scale, acc);
            }
        }
    }
    return hsy_dots_total(acc);
}

HSY_DOTS static float hsy_dots_q8_0(const uint8_t* block, const hsy_dots_head* h, const int16_t* x, const float* scales, size_t n) {
    __m256 acc = _mm256_setzero_ps();
    for (size_t b = 0; b < n / 32; b++, block += 34, x += 32) {
        __m256i w = _mm256_loadu_si256((const __m256i*)(const void*)(block + 2));
        __m256 s = hsy_dots_32(_mm256_srai_epi16(_mm256_slli_epi16(w, 8), 8), _mm256_srai_epi16(w, 8), x);
        acc = _mm256_fmadd_ps(s, _mm256_set1_ps(h->scales[b] * scales[b]), acc);
    }
    return hsy_dots_total(acc);
}

HSY_DOTS static float hsy_dots_q4_0(const uint8_t* block, const hsy_dots_head* h, const int16_t* x, const float* scales, size_t n) {
    __m256i eight = _mm256_set1_epi16(8);
    __m256 acc = _mm256_setzero_ps();
    for (size_t b = 0; b < n / 32; b++, block += 18, x += 32) {
        __m128i w = _mm_loadu_si128((const __m128i*)(const void*)(block + 2));
        __m256i all = _mm256_inserti128_si256(_mm256_castsi128_si256(w), _mm_srli_epi16(w, 4), 1);
        all = _mm256_and_si256(all, _mm256_set1_epi8(15));
        __m256i even = _mm256_and_si256(all, _mm256_set1_epi16(255)), odd = _mm256_srli_epi16(all, 8);
        __m256 s = hsy_dots_32(_mm256_sub_epi16(even, eight), _mm256_sub_epi16(odd, eight), x);
        acc = _mm256_fmadd_ps(s, _mm256_set1_ps(h->scales[b] * scales[b]), acc);
    }
    return hsy_dots_total(acc);
}

HSY_DOTS float hsy_dots_half(float* a, uint16_t* b, size_t n) {
    __m256 acc = _mm256_setzero_ps(), more = _mm256_setzero_ps();
    size_t i = 0;
    for (; i + 16 <= n; i += 16) {
        acc = _mm256_fmadd_ps(_mm256_loadu_ps(a + i), _mm256_cvtph_ps(_mm_loadu_si128((const __m128i*)(const void*)(b + i))), acc);
        more = _mm256_fmadd_ps(_mm256_loadu_ps(a + i + 8), _mm256_cvtph_ps(_mm_loadu_si128((const __m128i*)(const void*)(b + i + 8))), more);
    }
    float total = hsy_dots_total(_mm256_add_ps(acc, more));
    for (; i < n; i++) total += a[i] * _cvtsh_ss(b[i]);
    return total;
}

HSY_DOTS void hsy_dots_add_half(float* out, uint16_t* x, float w, size_t n) {
    size_t i = 0;
    for (; i + 8 <= n; i += 8) {
        __m256 v = _mm256_cvtph_ps(_mm_loadu_si128((const __m128i*)(const void*)(x + i)));
        _mm256_storeu_ps(out + i, _mm256_fmadd_ps(_mm256_set1_ps(w), v, _mm256_loadu_ps(out + i)));
    }
    for (; i < n; i++) out[i] += w * _cvtsh_ss(x[i]);
}

#elif defined(HSY_DOTS_NEON)
int32_t hsy_dots_ready(void) {
#if defined(__ARM_FEATURE_DOTPROD)
    return 1;
#elif defined(__linux__)
    return (getauxval(AT_HWCAP) & (1UL << 20)) != 0; /* HWCAP_ASIMDDP */
#elif defined(_WIN32)
    return IsProcessorFeaturePresent(43) != 0; /* PF_ARM_V82_DP_INSTRUCTIONS_AVAILABLE */
#else
    return 0;
#endif
}

/* `n` floats as 16-bit integers, 32 to a scale, each `256 * high + low` with both parts signed
   bytes: the 32 low parts, then the 32 high ones, so that bytes meet the bytes of the weights. */
HSY_DOTS void hsy_dots_lay(float* x, size_t n, int16_t* values, float* scales, float* sums) {
    int8_t* bytes = (int8_t*)values;
    for (size_t part = 0; part < n; part += 32, x += 32, bytes += 64) {
        float32x4_t v[8], top = vdupq_n_f32(0.0f), sum = vdupq_n_f32(0.0f);
        for (size_t i = 0; i < 8; i++) {
            v[i] = vld1q_f32(x + 4 * i);
            top = vmaxq_f32(top, vabsq_f32(v[i]));
            sum = vaddq_f32(sum, v[i]);
        }
        float most = vmaxvq_f32(top);
        scales[part / 32] = most / 16383.0f;
        sums[part / 32] = vaddvq_f32(sum);
        float inverse = most > 0.0f ? 16383.0f / most : 0.0f;
        for (size_t i = 0; i < 2; i++) {
            int16x8_t w[2];
            for (size_t j = 0; j < 2; j++) {
                int32x4_t a = vcvtaq_s32_f32(vmulq_n_f32(v[4 * i + 2 * j], inverse));
                int32x4_t b = vcvtaq_s32_f32(vmulq_n_f32(v[4 * i + 2 * j + 1], inverse));
                w[j] = vcombine_s16(vmovn_s32(a), vmovn_s32(b));
            }
            vst1q_s8(bytes + 16 * i, vcombine_s8(vmovn_s16(w[0]), vmovn_s16(w[1])));
            int16x8_t half = vdupq_n_s16(128);
            vst1q_s8(bytes + 32 + 16 * i, vcombine_s8(vshrn_n_s16(vaddq_s16(w[0], half), 8), vshrn_n_s16(vaddq_s16(w[1], half), 8)));
        }
    }
}

/* 32 weights by 32 inputs, as four sums. */
HSY_DOTS static inline float32x4_t hsy_dots_32(int8x16_t a, int8x16_t b, const int8_t* x) {
    int32x4_t zero = vdupq_n_s32(0);
    int32x4_t low = vdotq_s32(vdotq_s32(zero, a, vld1q_s8(x)), b, vld1q_s8(x + 16));
    int32x4_t high = vdotq_s32(vdotq_s32(zero, a, vld1q_s8(x + 32)), b, vld1q_s8(x + 48));
    return vcvtq_f32_s32(vaddq_s32(low, vshlq_n_s32(high, 8)));
}

/* 16 weights by 16 inputs, as four sums. */
HSY_DOTS static inline float32x4_t hsy_dots_16(int8x16_t a, const int8_t* x) {
    int32x4_t zero = vdupq_n_s32(0);
    return vcvtq_f32_s32(vaddq_s32(vdotq_s32(zero, a, vld1q_s8(x)), vshlq_n_s32(vdotq_s32(zero, a, vld1q_s8(x + 32)), 8)));
}

HSY_DOTS static float hsy_dots_q4_k(const uint8_t* block, const hsy_dots_head* h, const int16_t* values, const float* scales, const float* sums, size_t n) {
    const int8_t* x = (const int8_t*)values;
    uint8x16_t nibble = vdupq_n_u8(15);
    float32x4_t acc = vdupq_n_f32(0.0f), more = vdupq_n_f32(0.0f), minimums = vdupq_n_f32(0.0f);
    for (size_t p = 0; p < n / 32; p += 8, block += 144) {
        for (size_t j = 0; j < 8; j += 4) minimums = vfmaq_f32(minimums, vld1q_f32(h->least + p + j), vld1q_f32(sums + p + j));
        for (size_t j = 0; j < 4; j++, x += 128) {
            uint8x16_t u = vld1q_u8(block + 16 + 32 * j), v = vld1q_u8(block + 32 + 32 * j);
            float32x4_t low = hsy_dots_32(vreinterpretq_s8_u8(vandq_u8(u, nibble)), vreinterpretq_s8_u8(vandq_u8(v, nibble)), x);
            float32x4_t high = hsy_dots_32(vreinterpretq_s8_u8(vshrq_n_u8(u, 4)), vreinterpretq_s8_u8(vshrq_n_u8(v, 4)), x + 64);
            size_t at = p + 2 * j;
            acc = vfmaq_n_f32(acc, low, h->scales[at] * scales[at]);
            more = vfmaq_n_f32(more, high, h->scales[at + 1] * scales[at + 1]);
        }
    }
    return vaddvq_f32(vsubq_f32(vaddq_f32(acc, more), minimums));
}

/* Four bits and two bits of each byte, put together and centred on 0. */
HSY_DOTS static inline int8x16_t hsy_dots_six(uint8x16_t low, uint8x16_t high) {
    uint8x16_t whole = vorrq_u8(low, vshlq_n_u8(vandq_u8(high, vdupq_n_u8(3)), 4));
    return vsubq_s8(vreinterpretq_s8_u8(whole), vdupq_n_s8(32));
}

HSY_DOTS static float hsy_dots_q6_k(const uint8_t* block, const hsy_dots_head* head, const int16_t* values, const float* scales, size_t n) {
    const int8_t* x = (const int8_t*)values;
    uint8x16_t nibble = vdupq_n_u8(15);
    float32x4_t acc = vdupq_n_f32(0.0f);
    const float* sc = head->scales;
    for (size_t b = 0; b < n / 256; b++, block += 210) {
        for (size_t half = 0; half < 2; half++, x += 256, scales += 4, sc += 8) {
            for (size_t g = 0; g < 2; g++) {
                uint8x16_t a = vld1q_u8(block + 64 * half + 16 * g), c = vld1q_u8(block + 64 * half + 32 + 16 * g);
                uint8x16_t h = vld1q_u8(block + 128 + 32 * half + 16 * g);
                const int8_t* at = x + 16 * g;
                acc = vfmaq_n_f32(acc, hsy_dots_16(hsy_dots_six(vandq_u8(a, nibble), h), at), sc[g] * scales[0]);
                acc = vfmaq_n_f32(acc, hsy_dots_16(hsy_dots_six(vandq_u8(c, nibble), vshrq_n_u8(h, 2)), at + 64), sc[g + 2] * scales[1]);
                acc = vfmaq_n_f32(acc, hsy_dots_16(hsy_dots_six(vshrq_n_u8(a, 4), vshrq_n_u8(h, 4)), at + 128), sc[g + 4] * scales[2]);
                acc = vfmaq_n_f32(acc, hsy_dots_16(hsy_dots_six(vshrq_n_u8(c, 4), vshrq_n_u8(h, 6)), at + 192), sc[g + 6] * scales[3]);
            }
        }
    }
    return vaddvq_f32(acc);
}

HSY_DOTS static float hsy_dots_q8_0(const uint8_t* block, const hsy_dots_head* h, const int16_t* values, const float* scales, size_t n) {
    const int8_t* x = (const int8_t*)values;
    float32x4_t acc = vdupq_n_f32(0.0f);
    for (size_t b = 0; b < n / 32; b++, block += 34, x += 64) {
        const int8_t* q = (const int8_t*)block + 2;
        acc = vfmaq_n_f32(acc, hsy_dots_32(vld1q_s8(q), vld1q_s8(q + 16), x), h->scales[b] * scales[b]);
    }
    return vaddvq_f32(acc);
}

HSY_DOTS static float hsy_dots_q4_0(const uint8_t* block, const hsy_dots_head* h, const int16_t* values, const float* scales, size_t n) {
    const int8_t* x = (const int8_t*)values;
    int8x16_t eight = vdupq_n_s8(8);
    float32x4_t acc = vdupq_n_f32(0.0f);
    for (size_t b = 0; b < n / 32; b++, block += 18, x += 64) {
        uint8x16_t w = vld1q_u8(block + 2);
        int8x16_t low = vsubq_s8(vreinterpretq_s8_u8(vandq_u8(w, vdupq_n_u8(15))), eight);
        int8x16_t high = vsubq_s8(vreinterpretq_s8_u8(vshrq_n_u8(w, 4)), eight);
        acc = vfmaq_n_f32(acc, hsy_dots_32(low, high, x), h->scales[b] * scales[b]);
    }
    return vaddvq_f32(acc);
}

HSY_DOTS float hsy_dots_half(float* a, uint16_t* b, size_t n) {
    float32x4_t acc = vdupq_n_f32(0.0f), more = vdupq_n_f32(0.0f);
    size_t i = 0;
    for (; i + 8 <= n; i += 8) {
        acc = vfmaq_f32(acc, vld1q_f32(a + i), vcvt_f32_f16(vreinterpret_f16_u16(vld1_u16(b + i))));
        more = vfmaq_f32(more, vld1q_f32(a + i + 4), vcvt_f32_f16(vreinterpret_f16_u16(vld1_u16(b + i + 4))));
    }
    float total = vaddvq_f32(vaddq_f32(acc, more));
    for (; i < n; i++) total += a[i] * hsy_dots_float((const uint8_t*)(b + i));
    return total;
}

HSY_DOTS void hsy_dots_add_half(float* out, uint16_t* x, float w, size_t n) {
    size_t i = 0;
    for (; i + 4 <= n; i += 4) {
        float32x4_t v = vcvt_f32_f16(vreinterpret_f16_u16(vld1_u16(x + i)));
        vst1q_f32(out + i, vfmaq_n_f32(vld1q_f32(out + i), v, w));
    }
    for (; i < n; i++) out[i] += w * hsy_dots_float((const uint8_t*)(x + i));
}
#endif

#if defined(HSY_DOTS_AVX2) || defined(HSY_DOTS_NEON)
/* A row by `count` inputs, one after the other in `values` (`n` numbers each) and in `scales`
   and `sums` (one per 32 numbers), a part of the row at a time: it stays in the cache, and what
   comes before its weights is read once, for all of them. */
HSY_DOTS void hsy_dots_row(int32_t type, uint8_t* row, int16_t* values, float* scales, float* sums, size_t n, size_t count, float* out) {
    static const size_t bytes[4] = {144, 210, 34, 18};
    size_t numbers = type == HSY_DOTS_Q4_K || type == HSY_DOTS_Q6_K ? 256 : 32;
    hsy_dots_head head;
    for (size_t k = 0; k < count; k++) out[k] = 0.0f;
    for (size_t from = 0; from < n; from += HSY_DOTS_PART) {
        size_t part = n - from < HSY_DOTS_PART ? n - from : HSY_DOTS_PART;
        const uint8_t* src = row + from / numbers * bytes[type];
        hsy_dots_read(type, src, part, &head);
        for (size_t k = 0; k < count; k++) {
            const int16_t* x = values + k * n + from;
            const float* s = scales + (k * n + from) / 32;
            switch (type) {
                case HSY_DOTS_Q4_K: out[k] += hsy_dots_q4_k(src, &head, x, s, sums + (k * n + from) / 32, part); break;
                case HSY_DOTS_Q6_K: out[k] += hsy_dots_q6_k(src, &head, x, s, part); break;
                case HSY_DOTS_Q8_0: out[k] += hsy_dots_q8_0(src, &head, x, s, part); break;
                default: out[k] += hsy_dots_q4_0(src, &head, x, s, part);
            }
        }
    }
}
#else
int32_t hsy_dots_ready(void) { return 0; }
void hsy_dots_lay(float* x, size_t n, int16_t* values, float* scales, float* sums) { (void)x; (void)n; (void)values; (void)scales; (void)sums; }
void hsy_dots_row(int32_t type, uint8_t* row, int16_t* values, float* scales, float* sums, size_t n, size_t count, float* out) {
    (void)type; (void)row; (void)values; (void)scales; (void)sums; (void)n; (void)count; (void)out;
}
float hsy_dots_half(float* a, uint16_t* b, size_t n) { (void)a; (void)b; (void)n; return 0.0f; }
void hsy_dots_add_half(float* out, uint16_t* x, float w, size_t n) { (void)out; (void)x; (void)w; (void)n; }
#endif
