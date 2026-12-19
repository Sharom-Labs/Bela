/* Black-box bridge to the public FLINT 3 API. No FLINT objects cross into Rust. */
#include <flint/fmpz.h>
#include <flint/fmpz_poly.h>
#include <flint/fmpz_poly_factor.h>
#include <flint/fmpz_mpoly.h>
#include <flint/fmpz_mpoly_factor.h>
#include <stdint.h>
#include <stdlib.h>

/* large is a signed hexadecimal number or NULL for a small coefficient.
 * Each input exponent array has exactly nvars entries. */
typedef struct {
    const uint64_t *exps;
    const char *large;
    int32_t small;
} term;

/* Group zero with power zero is the factorization content. Otherwise the
 * receiver gets one nonzero term of a factor or gcd/cofactor group. */
typedef int (*sink)(void *, size_t, size_t, int64_t, const char *, const uint64_t *);

typedef struct {
    void *data;
    sink emit;
} output;

static int read_coefficient(fmpz_t value, const term *t) {
    if (t->large != NULL)
        return fmpz_set_str(value, t->large, 16) == 0;
    fmpz_set_si(value, t->small);
    return 1;
}

static int emit(const output *out, size_t group, size_t power,
                const fmpz_t c, const uint64_t *exps) {
    if (fmpz_fits_si(c))
        return out->emit(out->data, group, power, fmpz_get_si(c), NULL, exps);
    char *hex = fmpz_get_str(NULL, 16, c);
    if (hex == NULL)
        return 0;
    int ok = out->emit(out->data, group, power, 0, hex, exps);
    flint_free(hex);
    return ok;
}

static int read_poly(fmpz_poly_t p, fmpz_t scratch, const term *terms, size_t length) {
    for (size_t i = 0; i < length; ++i) {
        uint64_t exponent = terms[i].exps[0];
        slong degree = (slong)exponent;
        if (degree < 0 || (uint64_t)degree != exponent)
            return 0;
        if (terms[i].large == NULL) {
            fmpz_poly_set_coeff_si(p, degree, terms[i].small);
        } else {
            if (!read_coefficient(scratch, terms + i))
                return 0;
            fmpz_poly_set_coeff_fmpz(p, degree, scratch);
        }
    }
    return 1;
}

static int emit_poly(const output *out, size_t group, size_t power, const fmpz_poly_t p) {
    for (slong i = fmpz_poly_length(p); i-- > 0;) {
        const fmpz *value = fmpz_poly_get_coeff_ptr(p, i);
        uint64_t exps[1] = {(uint64_t)i};
        if (!fmpz_is_zero(value) && !emit(out, group, power, value, exps))
            return 0;
    }
    return 1;
}

static int univariate(int operation, const term *a, size_t alen, const term *b,
                      size_t blen, const output *out) {
    fmpz_poly_t aa, bb, g;
    fmpz_t c;
    int ok = 0;
    fmpz_init(c);
    fmpz_poly_init(aa);
    fmpz_poly_init(bb);
    fmpz_poly_init(g);
    if (!read_poly(aa, c, a, alen) || !read_poly(bb, c, b, blen))
        goto done;
    if (operation == 0) {
        fmpz_poly_factor_t factors;
        fmpz_poly_factor_init(factors);
        fmpz_poly_factor(factors, aa);
        /* The constant, count and exponents are documented public fields of
         * fmpz_poly_factor_struct. The C compiler uses the installed ABI. */
        ok = emit(out, 0, 0, &factors->c, NULL);
        for (slong i = 0; ok && i < factors->num; ++i)
            ok = factors->exp[i] > 0 && emit_poly(out, (size_t)i + 1,
                                                (size_t)factors->exp[i], factors->p + i);
        fmpz_poly_factor_clear(factors);
    } else {
        fmpz_poly_gcd(g, aa, bb);
        ok = emit_poly(out, 0, 1, g);
        if (ok && operation == 2 && fmpz_poly_length(g) != 0) {
            fmpz_poly_t q;
            fmpz_poly_init(q);
            ok = fmpz_poly_divides(q, aa, g) && emit_poly(out, 1, 1, q)
              && fmpz_poly_divides(q, bb, g) && emit_poly(out, 2, 1, q);
            fmpz_poly_clear(q);
        }
    }
done:
    fmpz_poly_clear(g);
    fmpz_poly_clear(bb);
    fmpz_poly_clear(aa);
    fmpz_clear(c);
    return ok;
}

static int read_mpoly(fmpz_mpoly_t p, fmpz_t c, ulong *exps, size_t nvars,
                      const term *terms, size_t length, const fmpz_mpoly_ctx_t ctx) {
    for (size_t i = 0; i < length; ++i) {
        for (size_t j = 0; j < nvars; ++j) {
            exps[j] = (ulong)terms[i].exps[j];
            if ((uint64_t)exps[j] != terms[i].exps[j])
                return 0;
        }
        if (!read_coefficient(c, terms + i))
            return 0;
        fmpz_mpoly_push_term_fmpz_ui(p, c, exps, ctx);
    }
    fmpz_mpoly_sort_terms(p, ctx);
    fmpz_mpoly_combine_like_terms(p, ctx);
    return 1;
}

static int emit_mpoly(const output *out, size_t group, size_t power, const fmpz_mpoly_t p,
                      fmpz_t c, ulong *exps, uint64_t *wide, size_t nvars,
                      const fmpz_mpoly_ctx_t ctx) {
    for (slong i = 0; i < fmpz_mpoly_length(p, ctx); ++i) {
        if (!fmpz_mpoly_term_exp_fits_ui(p, i, ctx))
            return 0;
        fmpz_mpoly_get_term_exp_ui(exps, p, i, ctx);
        fmpz_mpoly_get_term_coeff_fmpz(c, p, i, ctx);
        for (size_t j = 0; j < nvars; ++j)
            wide[j] = exps[j];
        if (!emit(out, group, power, c, wide))
            return 0;
    }
    return 1;
}

static int multivariate(int operation, size_t nvars, const term *a, size_t alen,
                        const term *b, size_t blen, const output *out) {
    slong variables = (slong)nvars;
    if (variables < 1 || (size_t)variables != nvars || nvars > SIZE_MAX / sizeof(uint64_t))
        return 0;
    ulong *exps = malloc(nvars * sizeof(*exps));
    uint64_t *wide = malloc(nvars * sizeof(*wide));
    int ok = 0;
    if (exps == NULL || wide == NULL)
        goto free_arrays;
    fmpz_mpoly_ctx_t ctx;
    fmpz_mpoly_t aa, bb, g;
    fmpz_t c;
    fmpz_init(c);
    fmpz_mpoly_ctx_init(ctx, variables, ORD_LEX);
    fmpz_mpoly_init(aa, ctx);
    fmpz_mpoly_init(bb, ctx);
    fmpz_mpoly_init(g, ctx);
    if (!read_mpoly(aa, c, exps, nvars, a, alen, ctx) ||
        !read_mpoly(bb, c, exps, nvars, b, blen, ctx))
        goto done;
    if (operation == 0) {
        fmpz_mpoly_factor_t factors;
        fmpz_mpoly_factor_init(factors, ctx);
        if (fmpz_mpoly_factor(factors, aa, ctx)) {
            fmpz_mpoly_factor_get_constant_fmpz(c, factors, ctx);
            ok = emit(out, 0, 0, c, NULL);
            for (slong i = 0; ok && i < fmpz_mpoly_factor_length(factors, ctx); ++i) {
                slong power = fmpz_mpoly_factor_get_exp_si(factors, i, ctx);
                fmpz_mpoly_factor_get_base(g, factors, i, ctx);
                ok = power > 0 && emit_mpoly(out, (size_t)i + 1, (size_t)power, g,
                                            c, exps, wide, nvars, ctx);
            }
        }
        fmpz_mpoly_factor_clear(factors, ctx);
    } else if (operation == 2) {
        fmpz_mpoly_t abar, bbar;
        fmpz_mpoly_init(abar, ctx);
        fmpz_mpoly_init(bbar, ctx);
        ok = fmpz_mpoly_gcd_cofactors(g, abar, bbar, aa, bb, ctx)
          && emit_mpoly(out, 0, 1, g, c, exps, wide, nvars, ctx)
          && emit_mpoly(out, 1, 1, abar, c, exps, wide, nvars, ctx)
          && emit_mpoly(out, 2, 1, bbar, c, exps, wide, nvars, ctx);
        fmpz_mpoly_clear(bbar, ctx);
        fmpz_mpoly_clear(abar, ctx);
    } else {
        ok = fmpz_mpoly_gcd(g, aa, bb, ctx)
          && emit_mpoly(out, 0, 1, g, c, exps, wide, nvars, ctx);
    }
done:
    fmpz_mpoly_clear(g, ctx);
    fmpz_mpoly_clear(bb, ctx);
    fmpz_mpoly_clear(aa, ctx);
    fmpz_mpoly_ctx_clear(ctx);
    fmpz_clear(c);
free_arrays:
    free(wide);
    free(exps);
    return ok;
}

int bela_flint_compute(int operation, size_t nvars, const term *a, size_t alen,
                        const term *b, size_t blen, void *data, sink receiver) {
    output out = {data, receiver};
    return nvars == 1 ? univariate(operation, a, alen, b, blen, &out)
                      : multivariate(operation, nvars, a, alen, b, blen, &out);
}
