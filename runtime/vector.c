HSY_UNUSED static void @V@_reserve(@V@* v, size_t need) {
    if (v->cap >= need) return;
    size_t cap = v->cap ? v->cap * 2 : 4;
    while (cap < need) cap *= 2;
    v->data = hsy_realloc(v->data, cap * sizeof(@ITEM@));
    v->cap = cap;
}

HSY_UNUSED static void @V@_push(@V@* v, @ITEM@ x) {
    @V@_reserve(v, v->len + 1);
    v->data[v->len++] = x;
}

HSY_UNUSED static @OPTIONAL@ @V@_pop(@V@* v) {
    if (!v->len) return @NONE@;
    @ITEM@ x = v->data[--v->len];
    return @SOME@;
}

HSY_UNUSED static void @V@_insert(@V@* v, size_t i, @ITEM@ x) {
    if (i > v->len) hsy_panic();
    @V@_reserve(v, v->len + 1);
    memmove(v->data + i + 1, v->data + i, (v->len - i) * sizeof(@ITEM@));
    v->data[i] = x;
    v->len++;
}

HSY_UNUSED static @ITEM@ @V@_remove(@V@* v, size_t i) {
    if (i >= v->len) hsy_panic();
    @ITEM@ x = v->data[i];
    memmove(v->data + i, v->data + i + 1, (v->len - i - 1) * sizeof(@ITEM@));
    v->len--;
    return x;
}

HSY_UNUSED static void @V@_clear(@V@* v) {
    @DROP_ALL@
    v->len = 0;
}

HSY_UNUSED static void @V@_swap(@V@* v, size_t i, size_t j) {
    if (i >= v->len || j >= v->len) hsy_panic();
    @ITEM@ x = v->data[i];
    v->data[i] = v->data[j];
    v->data[j] = x;
}

