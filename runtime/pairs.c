/* `multiply_pairs(a, b)`: lane `i` of the result is `a[2i]*b[2i] + a[2i+1]*b[2i+1]`, in 32 bits,
   on `pairs` lanes. One instruction does four lanes: `pmaddwd` (SSE2), `vmull` and `vpadd`
   (NEON). The one sum that does not fit, four times -32768, stops the program. */
#if defined(__SSE2__)
#include <emmintrin.h>
#elif defined(__ARM_NEON) && defined(__aarch64__)
#include <arm_neon.h>
#endif
HSY_UNUSED static inline void hsy_multiply_pairs(const int16_t* a, const int16_t* b, int32_t* out, size_t pairs) {
    size_t i = 0;
#if defined(__SSE2__)
    for (; i + 4 <= pairs; i += 4) {
        __m128i sum = _mm_madd_epi16(_mm_loadu_si128((const __m128i*)(a + 2 * i)), _mm_loadu_si128((const __m128i*)(b + 2 * i)));
        if (_mm_movemask_epi8(_mm_cmpeq_epi32(sum, _mm_set1_epi32(INT32_MIN)))) hsy_panic_says("multiply_pairs: a sum does not fit in `i32`");
        _mm_storeu_si128((__m128i*)(out + i), sum);
    }
#elif defined(__ARM_NEON) && defined(__aarch64__)
    for (; i + 4 <= pairs; i += 4) {
        int16x8_t x = vld1q_s16(a + 2 * i);
        int16x8_t y = vld1q_s16(b + 2 * i);
        int32x4_t low = vmull_s16(vget_low_s16(x), vget_low_s16(y));
        int32x4_t high = vmull_high_s16(x, y);
        int64x2_t check_low = vpaddlq_s32(low);
        int64x2_t check_high = vpaddlq_s32(high);
        if (vgetq_lane_s64(check_low, 0) > INT32_MAX || vgetq_lane_s64(check_low, 1) > INT32_MAX
            || vgetq_lane_s64(check_high, 0) > INT32_MAX || vgetq_lane_s64(check_high, 1) > INT32_MAX)
            hsy_panic_says("multiply_pairs: a sum does not fit in `i32`");
        vst1q_s32(out + i, vpaddq_s32(low, high));
    }
#endif
    for (; i < pairs; i++) {
        int64_t sum = (int64_t)a[2 * i] * b[2 * i] + (int64_t)a[2 * i + 1] * b[2 * i + 1];
        if (sum > INT32_MAX) hsy_panic_says("multiply_pairs: a sum does not fit in `i32`");
        out[i] = (int32_t)sum;
    }
}

/* Four lanes at once, the size of one register: kept in registers, with no call. */
typedef int32_t hsy_pairs_v __attribute__((vector_size(16)));
typedef int16_t hsy_pairs_h __attribute__((vector_size(16)));
static inline __attribute__((always_inline)) hsy_pairs_v hsy_multiply_pairs4(hsy_pairs_h a, hsy_pairs_h b) {
#if defined(__SSE2__)
    __m128i sum = _mm_madd_epi16((__m128i)a, (__m128i)b);
    if (__builtin_expect(_mm_movemask_epi8(_mm_cmpeq_epi32(sum, _mm_set1_epi32(INT32_MIN))), 0)) hsy_panic_says("multiply_pairs: a sum does not fit in `i32`");
    return (hsy_pairs_v)sum;
#else
    hsy_pairs_v out;
    hsy_multiply_pairs((const int16_t*)&a, (const int16_t*)&b, (int32_t*)&out, 4);
    return out;
#endif
}
