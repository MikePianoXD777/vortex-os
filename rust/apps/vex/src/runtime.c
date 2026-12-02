/* El runtime de Vex: va pegado al principio de cada programa compilado.
 * Todo es `static` para que gcc quite lo que el programa no usa y pueda meter en línea lo pequeño.
 *
 * Memoria: cada objeto (texto, lista, mapa, canal, estructura) lleva un contador de referencias.
 * Mientras el programa tiene un solo hilo los contadores son sumas normales; al lanzar la primera
 * tarea pasan a ser atómicos. Los textos literales son inmortales (contador negativo). */
#define _GNU_SOURCE
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdarg.h>
#include <math.h>
#include <time.h>
#include <errno.h>
#include <unistd.h>
#include <signal.h>
#include <pthread.h>
#include <spawn.h>
#include <dirent.h>
#include <sys/stat.h>
#include <sys/wait.h>

extern char **environ;

#define VX_FRIO __attribute__((cold, noinline))
#define VX_PROBABLE(x) __builtin_expect(!!(x), 1)
#define VX_RARO(x) __builtin_expect(!!(x), 0)

typedef union { int64_t i; double f; void *p; } vx_val;

typedef struct vx_obj { int64_t rc; void (*drop)(struct vx_obj *); } vx_obj;

static int vx_hilos = 0;
static const char *vx_archivo = "";
static const char *const *vx_lineas = 0;
static int vx_nlineas = 0;
static int vx_argc = 0;
static char **vx_argv = 0;
static pthread_t vx_hilo_principal;

/* ── Errores al correr ───────────────────────────────────────────────────────────────────── */

static VX_FRIO __attribute__((noreturn)) void vx_fallo(int linea, const char *fmt, ...) {
    fflush(stdout);
    char msg[1024];
    va_list ap;
    va_start(ap, fmt);
    vsnprintf(msg, sizeof msg, fmt, ap);
    va_end(ap);
    int tty = isatty(2);
    const char *cian = tty ? "\x1b[36m" : "", *tenue = tty ? "\x1b[2m" : "", *fin = tty ? "\x1b[0m" : "";
    fprintf(stderr, "%s── ERROR AL CORRER ──────────────────────────── %s:%d%s\n\n%s\n", cian, vx_archivo, linea, fin, msg);
    if (linea >= 1 && linea <= vx_nlineas)
        fprintf(stderr, "\n%s%5d │%s %s\n", tenue, linea, fin, vx_lineas[linea - 1]);
    fputc('\n', stderr);
    exit(1);
}

static VX_FRIO __attribute__((noreturn)) void vx_sin_memoria(void) {
    fputs("Vex: se acabó la memoria.\n", stderr);
    abort();
}

static inline void *vx_alloc(size_t n) {
    void *p = malloc(n);
    if (VX_RARO(!p)) vx_sin_memoria();
    return p;
}

static inline void *vx_realloc(void *p, size_t n) {
    p = realloc(p, n);
    if (VX_RARO(!p)) vx_sin_memoria();
    return p;
}

static void vx_pila_rota(int sig) {
    (void)sig;
    static const char m[] =
        "\n── ERROR AL CORRER ──\n\nEl programa se quedó sin pila: seguramente una función se llama a sí misma sin parar.\n"
        "Revisa que tenga un caso en el que ya no se vuelva a llamar.\n\n";
    if (write(2, m, sizeof m - 1) < 0) {}
    _exit(1);
}

/* ── Conteo de referencias ───────────────────────────────────────────────────────────────── */

static inline void vx_retain(void *p) {
    vx_obj *o = (vx_obj *)p;
    if (!o || o->rc < 0) return;
    if (vx_hilos) __atomic_fetch_add(&o->rc, 1, __ATOMIC_RELAXED);
    else o->rc++;
}

static inline void vx_release(void *p) {
    vx_obj *o = (vx_obj *)p;
    if (!o || o->rc < 0) return;
    int64_t n = vx_hilos ? __atomic_sub_fetch(&o->rc, 1, __ATOMIC_ACQ_REL) : --o->rc;
    if (n == 0) o->drop(o);
}

static inline void *vx_retener(void *p) { vx_retain(p); return p; }

/* ── Textos (UTF-8, no se cambian nunca) ─────────────────────────────────────────────────── */

typedef struct { vx_obj h; int64_t len; char s[]; } vx_text;

static void vx_text_drop(vx_obj *o) { free(o); }

static vx_text *vx_text_n(const char *s, int64_t n) {
    vx_text *t = (vx_text *)vx_alloc(sizeof(vx_text) + (size_t)n + 1);
    t->h.rc = 1;
    t->h.drop = vx_text_drop;
    t->len = n;
    if (n) memcpy(t->s, s, (size_t)n);
    t->s[n] = 0;
    return t;
}

static vx_text *vx_text_c(const char *s) { return vx_text_n(s, (int64_t)strlen(s)); }

static vx_text *vx_text_lit(const char *s, int64_t n) {
    vx_text *t = vx_text_n(s, n);
    t->h.rc = -1;
    return t;
}

static vx_text *vx_text_vacio;

/* Un constructor de textos que crece solo. */
typedef struct { char *p; int64_t len, cap; } vx_sb;

static inline void vx_sb_init(vx_sb *b) { b->len = 0; b->cap = 64; b->p = (char *)vx_alloc(64); }

static inline void vx_sb_crece(vx_sb *b, int64_t extra) {
    if (b->len + extra + 1 > b->cap) {
        while (b->len + extra + 1 > b->cap) b->cap *= 2;
        b->p = (char *)vx_realloc(b->p, (size_t)b->cap);
    }
}

static inline void vx_sb_n(vx_sb *b, const char *s, int64_t n) {
    vx_sb_crece(b, n);
    memcpy(b->p + b->len, s, (size_t)n);
    b->len += n;
}

static inline void vx_sb_char(vx_sb *b, char c) { vx_sb_crece(b, 1); b->p[b->len++] = c; }
static inline void vx_sb_text(vx_sb *b, vx_text *t) { vx_sb_n(b, t->s, t->len); }

static void vx_sb_int(vx_sb *b, int64_t n) {
    char tmp[24];
    int k = snprintf(tmp, sizeof tmp, "%lld", (long long)n);
    vx_sb_n(b, tmp, k);
}

static void vx_sb_float(vx_sb *b, double d) {
    char tmp[40];
    if (isnan(d)) { vx_sb_n(b, "nan", 3); return; }
    if (isinf(d)) { if (d < 0) vx_sb_n(b, "-inf", 4); else vx_sb_n(b, "inf", 3); return; }
    int k = 0;
    for (int prec = 1; prec <= 17; prec++) {
        k = snprintf(tmp, sizeof tmp, "%.*g", prec, d);
        if (strtod(tmp, 0) == d) break;
    }
    vx_sb_n(b, tmp, k);
    if (!memchr(tmp, '.', (size_t)k) && !memchr(tmp, 'e', (size_t)k)) vx_sb_n(b, ".0", 2);
}

static inline void vx_sb_bool(vx_sb *b, bool v) {
    if (v) vx_sb_n(b, "verdadero", 9); else vx_sb_n(b, "falso", 5);
}

static void vx_sb_quoted(vx_sb *b, vx_text *t) {
    vx_sb_char(b, '"');
    for (int64_t i = 0; i < t->len; i++) {
        char c = t->s[i];
        if (c == '"' || c == '\\') { vx_sb_char(b, '\\'); vx_sb_char(b, c); }
        else if (c == '\n') vx_sb_n(b, "\\n", 2);
        else if (c == '\t') vx_sb_n(b, "\\t", 2);
        else vx_sb_char(b, c);
    }
    vx_sb_char(b, '"');
}

static vx_text *vx_sb_fin(vx_sb *b) {
    vx_text *t = vx_text_n(b->p, b->len);
    free(b->p);
    return t;
}

static void vx_sb_imprime(vx_sb *b, FILE *f) {
    fwrite(b->p, 1, (size_t)b->len, f);
    free(b->p);
}

static vx_text *vx_text_int(int64_t n) { vx_sb b; vx_sb_init(&b); vx_sb_int(&b, n); return vx_sb_fin(&b); }
static vx_text *vx_text_float(double n) { vx_sb b; vx_sb_init(&b); vx_sb_float(&b, n); return vx_sb_fin(&b); }
static vx_text *vx_text_bool(bool n) { vx_sb b; vx_sb_init(&b); vx_sb_bool(&b, n); return vx_sb_fin(&b); }

static vx_text *vx_text_concat(vx_text *a, vx_text *b) {
    vx_text *t = vx_text_n(a->s, a->len + b->len);
    memcpy(t->s + a->len, b->s, (size_t)b->len);
    t->s[a->len + b->len] = 0;
    return t;
}

static inline bool vx_text_eq(vx_text *a, vx_text *b) {
    return a == b || (a->len == b->len && memcmp(a->s, b->s, (size_t)a->len) == 0);
}

static int vx_text_cmp(vx_text *a, vx_text *b) {
    int64_t n = a->len < b->len ? a->len : b->len;
    int c = memcmp(a->s, b->s, (size_t)n);
    if (c) return c;
    return a->len < b->len ? -1 : a->len > b->len;
}

static inline int vx_utf8_largo(unsigned char c) {
    return c < 0x80 ? 1 : (c >> 5) == 6 ? 2 : (c >> 4) == 14 ? 3 : (c >> 3) == 30 ? 4 : 1;
}

/* Cuántas letras (no bytes) tiene un texto. */
static int64_t vx_text_largo(vx_text *t) {
    int64_t n = 0;
    for (int64_t i = 0; i < t->len; i += vx_utf8_largo((unsigned char)t->s[i])) n++;
    return n;
}

/* El byte donde empieza la letra número `k` (o len). */
static int64_t vx_text_byte(vx_text *t, int64_t k) {
    int64_t i = 0;
    while (k > 0 && i < t->len) { i += vx_utf8_largo((unsigned char)t->s[i]); k--; }
    return i > t->len ? t->len : i;
}

static vx_text *vx_text_letra(vx_text *t, int64_t k, int linea) {
    if (k < 0) k += vx_text_largo(t);
    if (k < 0) vx_fallo(linea, "Pediste la letra número %lld de un texto, y las posiciones empiezan en 0.", (long long)k);
    int64_t i = vx_text_byte(t, k);
    if (i >= t->len)
        vx_fallo(linea, "El texto tiene %lld letras y pediste la número %lld (se cuenta desde 0).", (long long)vx_text_largo(t), (long long)k);
    return vx_text_n(t->s + i, vx_utf8_largo((unsigned char)t->s[i]));
}

static vx_text *vx_text_parte(vx_text *t, int64_t desde, int64_t hasta, bool hay_hasta) {
    int64_t total = vx_text_largo(t);
    if (!hay_hasta) hasta = total;
    if (desde < 0) desde += total;
    if (hasta < 0) hasta += total;
    if (desde < 0) desde = 0;
    if (hasta > total) hasta = total;
    if (desde >= hasta) { vx_retain(vx_text_vacio); return vx_text_vacio; }
    int64_t a = vx_text_byte(t, desde), b = vx_text_byte(t, hasta);
    return vx_text_n(t->s + a, b - a);
}

static vx_text *vx_text_mayus(vx_text *t, bool mayus) {
    vx_text *r = vx_text_n(t->s, t->len);
    for (int64_t i = 0; i < r->len; i++) {
        unsigned char c = (unsigned char)r->s[i];
        if (mayus && c >= 'a' && c <= 'z') r->s[i] = (char)(c - 32);
        else if (!mayus && c >= 'A' && c <= 'Z') r->s[i] = (char)(c + 32);
        else if (c == 0xC3 && i + 1 < r->len) {
            /* á é í ó ú ñ ü y sus mayúsculas: en UTF-8 difieren en 0x20 en el segundo byte. */
            unsigned char d = (unsigned char)r->s[i + 1];
            if (mayus && d >= 0xA0 && d <= 0xBE && d != 0xB7) r->s[i + 1] = (char)(d - 0x20);
            else if (!mayus && d >= 0x80 && d <= 0x9E && d != 0x97) r->s[i + 1] = (char)(d + 0x20);
            i++;
        }
    }
    return r;
}

static inline bool vx_es_espacio(char c) { return c == ' ' || c == '\t' || c == '\n' || c == '\r'; }

static vx_text *vx_text_recorta(vx_text *t) {
    int64_t a = 0, b = t->len;
    while (a < b && vx_es_espacio(t->s[a])) a++;
    while (b > a && vx_es_espacio(t->s[b - 1])) b--;
    return vx_text_n(t->s + a, b - a);
}

static int64_t vx_text_busca_byte(vx_text *t, vx_text *buscado, int64_t desde) {
    if (buscado->len == 0) return desde;
    if (buscado->len > t->len) return -1;
    const char *p = (const char *)memmem(t->s + desde, (size_t)(t->len - desde), buscado->s, (size_t)buscado->len);
    return p ? (int64_t)(p - t->s) : -1;
}

static bool vx_text_contiene(vx_text *t, vx_text *b) { return vx_text_busca_byte(t, b, 0) >= 0; }

static int64_t vx_text_busca(vx_text *t, vx_text *b) {
    int64_t i = vx_text_busca_byte(t, b, 0);
    if (i < 0) return -1;
    int64_t n = 0;
    for (int64_t k = 0; k < i; k += vx_utf8_largo((unsigned char)t->s[k])) n++;
    return n;
}

static bool vx_text_empieza(vx_text *t, vx_text *b) { return b->len <= t->len && memcmp(t->s, b->s, (size_t)b->len) == 0; }
static bool vx_text_termina(vx_text *t, vx_text *b) {
    return b->len <= t->len && memcmp(t->s + t->len - b->len, b->s, (size_t)b->len) == 0;
}

static vx_text *vx_text_reemplaza(vx_text *t, vx_text *a, vx_text *b) {
    if (a->len == 0) { vx_retain(t); return t; }
    vx_sb s; vx_sb_init(&s);
    int64_t i = 0;
    for (;;) {
        int64_t j = vx_text_busca_byte(t, a, i);
        if (j < 0) break;
        vx_sb_n(&s, t->s + i, j - i);
        vx_sb_text(&s, b);
        i = j + a->len;
    }
    vx_sb_n(&s, t->s + i, t->len - i);
    return vx_sb_fin(&s);
}

static vx_text *vx_text_repite(vx_text *t, int64_t n) {
    vx_sb s; vx_sb_init(&s);
    for (int64_t i = 0; i < n; i++) vx_sb_text(&s, t);
    return vx_sb_fin(&s);
}

static vx_text *vx_text_invierte(vx_text *t) {
    vx_text *r = vx_text_n(t->s, t->len);
    int64_t i = 0, o = t->len;
    while (i < t->len) {
        int n = vx_utf8_largo((unsigned char)t->s[i]);
        if (i + n > t->len) n = (int)(t->len - i);
        o -= n;
        memcpy(r->s + o, t->s + i, (size_t)n);
        i += n;
    }
    return r;
}

static int64_t vx_text_a_entero(vx_text *t, int linea) {
    const char *s = t->s;
    while (vx_es_espacio(*s)) s++;
    char *fin;
    errno = 0;
    long long n = strtoll(s, &fin, 10);
    while (vx_es_espacio(*fin)) fin++;
    if (fin == s || *fin || errno)
        vx_fallo(linea, "No pude convertir \"%s\" en un Entero: no es un número entero.", t->s);
    return n;
}

static double vx_text_a_decimal(vx_text *t, int linea) {
    const char *s = t->s;
    while (vx_es_espacio(*s)) s++;
    char *fin;
    double d = strtod(s, &fin);
    while (vx_es_espacio(*fin)) fin++;
    if (fin == s || *fin) vx_fallo(linea, "No pude convertir \"%s\" en un Decimal: no es un número.", t->s);
    return d;
}

/* ── Listas ──────────────────────────────────────────────────────────────────────────────── */

/* Los elementos ocupan 8 bytes (vx_val), salvo en las listas de Lógicos, que usan 1 byte cada uno (esz = 1). */
typedef struct {
    vx_obj h;
    int64_t len, cap;
    bool obj;
    uint8_t esz;
    union { vx_val *it; uint8_t *b; };
} vx_list;

static void vx_list_drop(vx_obj *o) {
    vx_list *l = (vx_list *)o;
    if (l->obj) for (int64_t i = 0; i < l->len; i++) vx_release(l->it[i].p);
    free(l->it);
    free(l);
}

static vx_list *vx_list_new(bool obj, int esz, int64_t cap) {
    vx_list *l = (vx_list *)vx_alloc(sizeof(vx_list));
    l->h.rc = 1;
    l->h.drop = vx_list_drop;
    l->len = 0;
    l->cap = cap < 4 ? 4 : cap;
    l->obj = obj;
    l->esz = (uint8_t)esz;
    l->it = (vx_val *)vx_alloc((size_t)esz * (size_t)l->cap);
    return l;
}

static inline vx_val vx_list_lee(vx_list *l, int64_t k) {
    if (l->esz == 1) return (vx_val){.i = l->b[k]};
    return l->it[k];
}

static inline void vx_list_pon(vx_list *l, int64_t k, vx_val v) {
    if (l->esz == 1) l->b[k] = (uint8_t)v.i;
    else l->it[k] = v;
}

static VX_FRIO void vx_list_crece(vx_list *l) {
    l->cap *= 2;
    l->it = (vx_val *)vx_realloc(l->it, (size_t)l->esz * (size_t)l->cap);
}

static inline void vx_list_push(vx_list *l, vx_val v) {
    if (VX_RARO(l->len == l->cap)) vx_list_crece(l);
    if (l->obj) vx_retain(v.p);
    vx_list_pon(l, l->len++, v);
}

static VX_FRIO __attribute__((noreturn)) void vx_fuera(int linea, int64_t i, int64_t len) {
    if (len == 0) vx_fallo(linea, "La lista está vacía y pediste el elemento %lld.", (long long)i);
    vx_fallo(linea, "La lista tiene %lld elemento%s (del 0 al %lld) y pediste el %lld.", (long long)len, len == 1 ? "" : "s",
             (long long)(len - 1), (long long)i);
}

/* Las posiciones negativas cuentan desde el final: l[-1] es el último. */
static inline int64_t vx_pos(vx_list *l, int64_t i, int linea) {
    int64_t k = i < 0 ? i + l->len : i;
    if (VX_RARO((uint64_t)k >= (uint64_t)l->len)) vx_fuera(linea, i, l->len);
    return k;
}

/* Lectura y escritura rápidas: 8 para las listas normales, 1 para las de Lógicos. */
static inline vx_val vx_list_get8(vx_list *l, int64_t i, int linea) { return l->it[vx_pos(l, i, linea)]; }
static inline bool vx_list_get1(vx_list *l, int64_t i, int linea) { return l->b[vx_pos(l, i, linea)]; }
static inline void vx_list_set1(vx_list *l, int64_t i, bool v, int linea) { l->b[vx_pos(l, i, linea)] = v; }

static inline void vx_list_set8(vx_list *l, int64_t i, vx_val v, int linea) {
    int64_t k = vx_pos(l, i, linea);
    if (l->obj) { vx_retain(v.p); vx_release(l->it[k].p); }
    l->it[k] = v;
}

static inline vx_val vx_list_get(vx_list *l, int64_t i, int linea) { return vx_list_lee(l, vx_pos(l, i, linea)); }

static inline void vx_list_set(vx_list *l, int64_t i, vx_val v, int linea) {
    if (l->esz == 1) vx_list_set1(l, i, (bool)v.i, linea);
    else vx_list_set8(l, i, v, linea);
}

/* Devuelve el valor con su referencia (quien lo recibe lo suelta). */
static vx_val vx_list_saca(vx_list *l, int linea) {
    if (l->len == 0) vx_fallo(linea, "No puedo sacar nada: la lista está vacía.");
    return vx_list_lee(l, --l->len);
}

static vx_val vx_list_quita(vx_list *l, int64_t i, int linea) {
    int64_t k = vx_pos(l, i, linea);
    vx_val v = vx_list_lee(l, k);
    memmove(l->b + k * l->esz, l->b + (k + 1) * l->esz, (size_t)l->esz * (size_t)(l->len - k - 1));
    l->len--;
    return v;
}

static void vx_list_inserta(vx_list *l, int64_t i, vx_val v, int linea) {
    int64_t k = i < 0 ? i + l->len : i;
    if (k < 0 || k > l->len) vx_fallo(linea, "No puedo insertar en la posición %lld de una lista de %lld.", (long long)i, (long long)l->len);
    vx_list_push(l, v);
    memmove(l->b + (k + 1) * l->esz, l->b + k * l->esz, (size_t)l->esz * (size_t)(l->len - 1 - k));
    vx_list_pon(l, k, v);
}

static vx_list *vx_list_copia(vx_list *l) {
    vx_list *r = vx_list_new(l->obj, l->esz, l->len);
    for (int64_t i = 0; i < l->len; i++) vx_list_push(r, vx_list_lee(l, i));
    return r;
}

static vx_list *vx_list_concat(vx_list *a, vx_list *b) {
    vx_list *r = vx_list_new(a->obj, a->esz, a->len + b->len);
    for (int64_t i = 0; i < a->len; i++) vx_list_push(r, vx_list_lee(a, i));
    for (int64_t i = 0; i < b->len; i++) vx_list_push(r, vx_list_lee(b, i));
    return r;
}

static vx_list *vx_list_parte(vx_list *l, int64_t desde, int64_t hasta, bool hay_hasta) {
    if (!hay_hasta) hasta = l->len;
    if (desde < 0) desde += l->len;
    if (hasta < 0) hasta += l->len;
    if (desde < 0) desde = 0;
    if (hasta > l->len) hasta = l->len;
    vx_list *r = vx_list_new(l->obj, l->esz, hasta - desde);
    for (int64_t i = desde; i < hasta; i++) vx_list_push(r, vx_list_lee(l, i));
    return r;
}

static void vx_list_invierte(vx_list *l) {
    for (int64_t i = 0, j = l->len - 1; i < j; i++, j--) {
        vx_val t = vx_list_lee(l, i);
        vx_list_pon(l, i, vx_list_lee(l, j));
        vx_list_pon(l, j, t);
    }
}

static int vx_cmp_int(const void *a, const void *b) {
    int64_t x = ((const vx_val *)a)->i, y = ((const vx_val *)b)->i;
    return (x > y) - (x < y);
}
static int vx_cmp_float(const void *a, const void *b) {
    double x = ((const vx_val *)a)->f, y = ((const vx_val *)b)->f;
    return (x > y) - (x < y);
}
static int vx_cmp_text(const void *a, const void *b) {
    return vx_text_cmp((vx_text *)((const vx_val *)a)->p, (vx_text *)((const vx_val *)b)->p);
}

static int64_t vx_list_busca_int(vx_list *l, int64_t v) { for (int64_t i = 0; i < l->len; i++) if (vx_list_lee(l, i).i == v) return i; return -1; }
static int64_t vx_list_busca_float(vx_list *l, double v) { for (int64_t i = 0; i < l->len; i++) if (l->it[i].f == v) return i; return -1; }
static int64_t vx_list_busca_text(vx_list *l, vx_text *v) {
    for (int64_t i = 0; i < l->len; i++) if (vx_text_eq((vx_text *)l->it[i].p, v)) return i;
    return -1;
}

static int64_t vx_list_suma_int(vx_list *l) { int64_t s = 0; for (int64_t i = 0; i < l->len; i++) s += l->it[i].i; return s; }
static double vx_list_suma_float(vx_list *l) { double s = 0; for (int64_t i = 0; i < l->len; i++) s += l->it[i].f; return s; }
static int64_t vx_list_extremo_int(vx_list *l, bool max, int linea) {
    if (!l->len) vx_fallo(linea, "No hay %s en una lista vacía.", max ? "máximo" : "mínimo");
    int64_t r = l->it[0].i;
    for (int64_t i = 1; i < l->len; i++) if (max ? l->it[i].i > r : l->it[i].i < r) r = l->it[i].i;
    return r;
}
static double vx_list_extremo_float(vx_list *l, bool max, int linea) {
    if (!l->len) vx_fallo(linea, "No hay %s en una lista vacía.", max ? "máximo" : "mínimo");
    double r = l->it[0].f;
    for (int64_t i = 1; i < l->len; i++) if (max ? l->it[i].f > r : l->it[i].f < r) r = l->it[i].f;
    return r;
}

static vx_list *vx_text_divide(vx_text *t, vx_text *sep) {
    vx_list *l = vx_list_new(true, 8, 8);
    if (!sep) {
        /* Sin separador: por espacios, sin pedazos vacíos. */
        int64_t i = 0;
        while (i < t->len) {
            while (i < t->len && vx_es_espacio(t->s[i])) i++;
            int64_t j = i;
            while (j < t->len && !vx_es_espacio(t->s[j])) j++;
            if (j > i) { vx_text *p = vx_text_n(t->s + i, j - i); vx_list_push(l, (vx_val){.p = p}); vx_release(p); }
            i = j;
        }
        return l;
    }
    if (sep->len == 0) {
        for (int64_t i = 0; i < t->len;) {
            int n = vx_utf8_largo((unsigned char)t->s[i]);
            vx_text *p = vx_text_n(t->s + i, n);
            vx_list_push(l, (vx_val){.p = p});
            vx_release(p);
            i += n;
        }
        return l;
    }
    int64_t i = 0;
    for (;;) {
        int64_t j = vx_text_busca_byte(t, sep, i);
        int64_t fin = j < 0 ? t->len : j;
        vx_text *p = vx_text_n(t->s + i, fin - i);
        vx_list_push(l, (vx_val){.p = p});
        vx_release(p);
        if (j < 0) break;
        i = j + sep->len;
    }
    return l;
}

static vx_list *vx_text_lineas(vx_text *t) {
    vx_list *l = vx_list_new(true, 8, 8);
    int64_t i = 0;
    while (i < t->len) {
        int64_t j = i;
        while (j < t->len && t->s[j] != '\n') j++;
        int64_t fin = (j > i && t->s[j - 1] == '\r') ? j - 1 : j;
        vx_text *p = vx_text_n(t->s + i, fin - i);
        vx_list_push(l, (vx_val){.p = p});
        vx_release(p);
        i = j + 1;
    }
    return l;
}

static vx_text *vx_list_une(vx_list *l, vx_text *sep) {
    vx_sb b; vx_sb_init(&b);
    for (int64_t i = 0; i < l->len; i++) {
        if (i && sep) vx_sb_text(&b, sep);
        vx_sb_text(&b, (vx_text *)l->it[i].p);
    }
    return vx_sb_fin(&b);
}

/* ── Mapas (guardan el orden en que se metieron las llaves) ──────────────────────────────── */

typedef struct { vx_val k, v; uint64_t hash; bool vivo; } vx_ent;
typedef struct {
    vx_obj h;
    bool ktext, vobj;
    vx_ent *e;
    int64_t ne, cap_e, vivos;
    int64_t *idx; /* 0 = vacío, -1 = borrado, n = entrada n-1 */
    int64_t cap_idx;
} vx_map;

static inline uint64_t vx_hash_int(int64_t x) {
    uint64_t z = (uint64_t)x + 0x9e3779b97f4a7c15ULL;
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ULL;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebULL;
    return z ^ (z >> 31);
}

static inline uint64_t vx_hash_text(vx_text *t) {
    uint64_t h = 0xcbf29ce484222325ULL;
    for (int64_t i = 0; i < t->len; i++) { h ^= (unsigned char)t->s[i]; h *= 0x100000001b3ULL; }
    return h ^ (h >> 32);
}

static inline uint64_t vx_map_hash(vx_map *m, vx_val k) { return m->ktext ? vx_hash_text((vx_text *)k.p) : vx_hash_int(k.i); }

static inline bool vx_map_igual(vx_map *m, vx_val a, vx_val b) {
    return m->ktext ? vx_text_eq((vx_text *)a.p, (vx_text *)b.p) : a.i == b.i;
}

static void vx_map_drop(vx_obj *o) {
    vx_map *m = (vx_map *)o;
    for (int64_t i = 0; i < m->ne; i++) {
        if (!m->e[i].vivo) continue;
        if (m->ktext) vx_release(m->e[i].k.p);
        if (m->vobj) vx_release(m->e[i].v.p);
    }
    free(m->e);
    free(m->idx);
    free(m);
}

static vx_map *vx_map_new(bool ktext, bool vobj) {
    vx_map *m = (vx_map *)vx_alloc(sizeof(vx_map));
    m->h.rc = 1;
    m->h.drop = vx_map_drop;
    m->ktext = ktext;
    m->vobj = vobj;
    m->ne = 0;
    m->cap_e = 8;
    m->vivos = 0;
    m->e = (vx_ent *)vx_alloc(sizeof(vx_ent) * 8);
    m->cap_idx = 16;
    m->idx = (int64_t *)calloc(16, sizeof(int64_t));
    if (!m->idx) vx_sin_memoria();
    return m;
}

/* La posición en idx de la llave (o -1). */
static int64_t vx_map_slot(vx_map *m, vx_val k, uint64_t h) {
    uint64_t mask = (uint64_t)m->cap_idx - 1;
    for (uint64_t i = h & mask;; i = (i + 1) & mask) {
        int64_t x = m->idx[i];
        if (x == 0) return -1;
        if (x > 0 && m->e[x - 1].hash == h && vx_map_igual(m, m->e[x - 1].k, k)) return (int64_t)i;
    }
}

static void vx_map_rehace(vx_map *m) {
    /* Compacta las entradas vivas y reconstruye el índice al doble si hace falta. */
    int64_t j = 0;
    for (int64_t i = 0; i < m->ne; i++) if (m->e[i].vivo) m->e[j++] = m->e[i];
    m->ne = j;
    while (m->cap_idx < (m->ne + 1) * 2) m->cap_idx *= 2;
    free(m->idx);
    m->idx = (int64_t *)calloc((size_t)m->cap_idx, sizeof(int64_t));
    if (!m->idx) vx_sin_memoria();
    uint64_t mask = (uint64_t)m->cap_idx - 1;
    for (int64_t i = 0; i < m->ne; i++) {
        uint64_t s = m->e[i].hash & mask;
        while (m->idx[s]) s = (s + 1) & mask;
        m->idx[s] = i + 1;
    }
}

static void vx_map_set(vx_map *m, vx_val k, vx_val v) {
    uint64_t h = vx_map_hash(m, k);
    int64_t s = vx_map_slot(m, k, h);
    if (m->vobj) vx_retain(v.p);
    if (s >= 0) {
        vx_ent *e = &m->e[m->idx[s] - 1];
        if (m->vobj) vx_release(e->v.p);
        e->v = v;
        return;
    }
    if ((m->ne + 1) * 2 > m->cap_idx) vx_map_rehace(m);
    if (m->ne == m->cap_e) { m->cap_e *= 2; m->e = (vx_ent *)vx_realloc(m->e, sizeof(vx_ent) * (size_t)m->cap_e); }
    if (m->ktext) vx_retain(k.p);
    m->e[m->ne] = (vx_ent){k, v, h, true};
    uint64_t mask = (uint64_t)m->cap_idx - 1;
    uint64_t i = h & mask;
    while (m->idx[i] > 0) i = (i + 1) & mask;
    m->idx[i] = ++m->ne;
    m->vivos++;
}

static VX_FRIO __attribute__((noreturn)) void vx_sin_llave(vx_map *m, vx_val k, int linea) {
    if (m->ktext) vx_fallo(linea, "El mapa no tiene la llave \"%s\".\n\nPista: revisa antes con mapa.tiene(llave).", ((vx_text *)k.p)->s);
    vx_fallo(linea, "El mapa no tiene la llave %lld.\n\nPista: revisa antes con mapa.tiene(llave).", (long long)k.i);
}

static inline vx_val vx_map_get(vx_map *m, vx_val k, int linea) {
    int64_t s = vx_map_slot(m, k, vx_map_hash(m, k));
    if (VX_RARO(s < 0)) vx_sin_llave(m, k, linea);
    return m->e[m->idx[s] - 1].v;
}

static bool vx_map_tiene(vx_map *m, vx_val k) { return vx_map_slot(m, k, vx_map_hash(m, k)) >= 0; }

static void vx_map_quita(vx_map *m, vx_val k) {
    int64_t s = vx_map_slot(m, k, vx_map_hash(m, k));
    if (s < 0) return;
    vx_ent *e = &m->e[m->idx[s] - 1];
    if (m->ktext) vx_release(e->k.p);
    if (m->vobj) vx_release(e->v.p);
    e->vivo = false;
    m->idx[s] = -1;
    m->vivos--;
}

static vx_list *vx_map_llaves(vx_map *m, bool valores, int esz) {
    vx_list *l = vx_list_new(valores ? m->vobj : m->ktext, esz, m->vivos);
    for (int64_t i = 0; i < m->ne; i++) if (m->e[i].vivo) vx_list_push(l, valores ? m->e[i].v : m->e[i].k);
    return l;
}

static vx_map *vx_map_copia(vx_map *m) {
    vx_map *r = vx_map_new(m->ktext, m->vobj);
    for (int64_t i = 0; i < m->ne; i++) if (m->e[i].vivo) vx_map_set(r, m->e[i].k, m->e[i].v);
    return r;
}

/* ── Tareas y canales ────────────────────────────────────────────────────────────────────── */

static pthread_mutex_t vx_tareas_m = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t vx_tareas_c = PTHREAD_COND_INITIALIZER;
static int64_t vx_tareas_vivas = 0;

static void vx_tarea_fin(void) {
    pthread_mutex_lock(&vx_tareas_m);
    if (--vx_tareas_vivas == 0) pthread_cond_broadcast(&vx_tareas_c);
    pthread_mutex_unlock(&vx_tareas_m);
}

static void vx_lanzar(void *(*f)(void *), void *arg) {
    vx_hilos = 1;
    pthread_mutex_lock(&vx_tareas_m);
    vx_tareas_vivas++;
    pthread_mutex_unlock(&vx_tareas_m);
    pthread_attr_t at;
    pthread_attr_init(&at);
    pthread_attr_setdetachstate(&at, PTHREAD_CREATE_DETACHED);
    pthread_attr_setstacksize(&at, 8u << 20);
    pthread_t t;
    if (pthread_create(&t, &at, f, arg) != 0) vx_fallo(0, "No se pudo lanzar otra tarea: el sistema ya no deja crear más hilos.");
    pthread_attr_destroy(&at);
}

static void vx_espera_todas(void) {
    pthread_mutex_lock(&vx_tareas_m);
    while (vx_tareas_vivas > 0) pthread_cond_wait(&vx_tareas_c, &vx_tareas_m);
    pthread_mutex_unlock(&vx_tareas_m);
}

typedef struct {
    vx_obj h;
    pthread_mutex_t m;
    pthread_cond_t c;
    vx_val *q;
    int64_t cab, len, cap;
    bool obj, cerrado;
} vx_chan;

static void vx_chan_drop(vx_obj *o) {
    vx_chan *c = (vx_chan *)o;
    if (c->obj) for (int64_t i = 0; i < c->len; i++) vx_release(c->q[(c->cab + i) % c->cap].p);
    free(c->q);
    pthread_mutex_destroy(&c->m);
    pthread_cond_destroy(&c->c);
    free(c);
}

static vx_chan *vx_chan_new(bool obj) {
    vx_chan *c = (vx_chan *)vx_alloc(sizeof(vx_chan));
    c->h.rc = 1;
    c->h.drop = vx_chan_drop;
    pthread_mutex_init(&c->m, 0);
    pthread_cond_init(&c->c, 0);
    c->cap = 16;
    c->q = (vx_val *)vx_alloc(sizeof(vx_val) * 16);
    c->cab = c->len = 0;
    c->obj = obj;
    c->cerrado = false;
    return c;
}

static void vx_chan_envia(vx_chan *c, vx_val v, int linea) {
    pthread_mutex_lock(&c->m);
    if (c->cerrado) { pthread_mutex_unlock(&c->m); vx_fallo(linea, "Enviaste algo por un canal que ya estaba cerrado."); }
    if (c->len == c->cap) {
        vx_val *q = (vx_val *)vx_alloc(sizeof(vx_val) * (size_t)c->cap * 2);
        for (int64_t i = 0; i < c->len; i++) q[i] = c->q[(c->cab + i) % c->cap];
        free(c->q);
        c->q = q;
        c->cab = 0;
        c->cap *= 2;
    }
    if (c->obj) vx_retain(v.p);
    c->q[(c->cab + c->len) % c->cap] = v;
    c->len++;
    pthread_cond_signal(&c->c);
    pthread_mutex_unlock(&c->m);
}

/* Espera un valor. Devuelve false si el canal se cerró y ya no hay nada. El valor sale con su referencia. */
static bool vx_chan_recibe_opt(vx_chan *c, vx_val *out, int linea) {
    pthread_mutex_lock(&c->m);
    while (c->len == 0 && !c->cerrado) {
        if (pthread_equal(pthread_self(), vx_hilo_principal)) {
            pthread_mutex_lock(&vx_tareas_m);
            int64_t vivas = vx_tareas_vivas;
            pthread_mutex_unlock(&vx_tareas_m);
            if (vivas == 0 && c->len == 0 && !c->cerrado) {
                pthread_mutex_unlock(&c->m);
                vx_fallo(linea, "El programa se quedaría esperando para siempre: estás esperando algo de un canal, pero ya no hay\n"
                                "ninguna tarea corriendo que pueda enviarlo.\n\nPista: cierra el canal con c.cierra() cuando termines de enviar.");
            }
            struct timespec ts;
            clock_gettime(CLOCK_REALTIME, &ts);
            ts.tv_nsec += 20 * 1000 * 1000;
            if (ts.tv_nsec >= 1000000000) { ts.tv_sec++; ts.tv_nsec -= 1000000000; }
            pthread_cond_timedwait(&c->c, &c->m, &ts);
        } else {
            pthread_cond_wait(&c->c, &c->m);
        }
    }
    if (c->len == 0) { pthread_mutex_unlock(&c->m); return false; }
    *out = c->q[c->cab];
    c->cab = (c->cab + 1) % c->cap;
    c->len--;
    pthread_mutex_unlock(&c->m);
    return true;
}

static vx_val vx_chan_recibe(vx_chan *c, int linea) {
    vx_val v;
    if (!vx_chan_recibe_opt(c, &v, linea)) vx_fallo(linea, "El canal está cerrado y ya no tiene nada que recibir.");
    return v;
}

static void vx_chan_cierra(vx_chan *c) {
    pthread_mutex_lock(&c->m);
    c->cerrado = true;
    pthread_cond_broadcast(&c->c);
    pthread_mutex_unlock(&c->m);
}

/* ── Pantalla, teclado y números ─────────────────────────────────────────────────────────── */

static vx_text *vx_lee_linea(vx_text *aviso) {
    if (aviso) { fwrite(aviso->s, 1, (size_t)aviso->len, stdout); }
    fflush(stdout);
    char *linea = 0;
    size_t cap = 0;
    ssize_t n = getline(&linea, &cap, stdin);
    if (n < 0) { free(linea); vx_retain(vx_text_vacio); return vx_text_vacio; }
    while (n > 0 && (linea[n - 1] == '\n' || linea[n - 1] == '\r')) n--;
    vx_text *t = vx_text_n(linea, n);
    free(linea);
    return t;
}

static inline int64_t vx_div(int64_t a, int64_t b, int linea) {
    if (VX_RARO(b == 0)) vx_fallo(linea, "División entre cero.");
    if (VX_RARO(b == -1)) return (int64_t)(0 - (uint64_t)a);
    return a / b;
}

static inline int64_t vx_mod(int64_t a, int64_t b, int linea) {
    if (VX_RARO(b == 0)) vx_fallo(linea, "División entre cero (al sacar el residuo con %%).");
    if (VX_RARO(b == -1)) return 0;
    return a % b;
}

static uint64_t vx_azar_estado;
static int64_t vx_azar(int64_t a, int64_t b, int linea) {
    if (a > b) vx_fallo(linea, "azar(%lld, %lld): el primero tiene que ser menor o igual que el segundo.", (long long)a, (long long)b);
    if (!vx_azar_estado) {
        struct timespec ts;
        clock_gettime(CLOCK_REALTIME, &ts);
        vx_azar_estado = (uint64_t)ts.tv_nsec ^ ((uint64_t)ts.tv_sec << 20) ^ (uint64_t)getpid();
    }
    vx_azar_estado ^= vx_azar_estado << 13;
    vx_azar_estado ^= vx_azar_estado >> 7;
    vx_azar_estado ^= vx_azar_estado << 17;
    uint64_t rango = (uint64_t)(b - a) + 1;
    return rango == 0 ? (int64_t)vx_azar_estado : a + (int64_t)(vx_azar_estado % rango);
}

static int64_t vx_ahora_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_REALTIME, &ts);
    return (int64_t)ts.tv_sec * 1000 + ts.tv_nsec / 1000000;
}

static void vx_duerme(int64_t ms) {
    if (ms <= 0) return;
    struct timespec ts = {ms / 1000, (ms % 1000) * 1000000};
    while (nanosleep(&ts, &ts) && errno == EINTR) {}
}

static vx_text *vx_fecha(void) {
    time_t t = time(0);
    struct tm tm;
    localtime_r(&t, &tm);
    char b[32];
    size_t n = strftime(b, sizeof b, "%Y-%m-%d %H:%M:%S", &tm);
    return vx_text_n(b, (int64_t)n);
}

/* ── Archivos ────────────────────────────────────────────────────────────────────────────── */

static vx_text *vx_lee_archivo(vx_text *ruta, int linea) {
    FILE *f = fopen(ruta->s, "rb");
    if (!f) vx_fallo(linea, "No pude leer el archivo \"%s\": %s.\n\nPista: revisa antes con existe(ruta).", ruta->s, strerror(errno));
    vx_sb b; vx_sb_init(&b);
    char tmp[65536];
    size_t n;
    while ((n = fread(tmp, 1, sizeof tmp, f)) > 0) vx_sb_n(&b, tmp, (int64_t)n);
    fclose(f);
    return vx_sb_fin(&b);
}

static void vx_escribe_archivo(vx_text *ruta, vx_text *t, bool agregar, int linea) {
    FILE *f = fopen(ruta->s, agregar ? "ab" : "wb");
    if (!f) vx_fallo(linea, "No pude escribir el archivo \"%s\": %s.", ruta->s, strerror(errno));
    fwrite(t->s, 1, (size_t)t->len, f);
    fclose(f);
}

static bool vx_existe(vx_text *ruta) { struct stat st; return stat(ruta->s, &st) == 0; }

static int vx_cmp_nombres(const void *a, const void *b) { return strcmp(*(char *const *)a, *(char *const *)b); }

static vx_list *vx_lista_carpeta(vx_text *ruta, int linea) {
    DIR *d = opendir(ruta->s);
    if (!d) vx_fallo(linea, "No pude abrir la carpeta \"%s\": %s.", ruta->s, strerror(errno));
    vx_list *l = vx_list_new(true, 8, 16);
    struct dirent *e;
    while ((e = readdir(d))) {
        if (!strcmp(e->d_name, ".") || !strcmp(e->d_name, "..")) continue;
        vx_text *t = vx_text_c(e->d_name);
        vx_list_push(l, (vx_val){.p = t});
        vx_release(t);
    }
    closedir(d);
    qsort(l->it, (size_t)l->len, sizeof(vx_val), vx_cmp_text);
    return l;
}

static void vx_borra_archivo(vx_text *ruta, int linea) {
    if (unlink(ruta->s) != 0 && rmdir(ruta->s) != 0)
        vx_fallo(linea, "No pude borrar \"%s\": %s.", ruta->s, strerror(errno));
}

static void vx_crea_carpeta(vx_text *ruta, int linea) {
    char tmp[4096];
    if ((size_t)ruta->len >= sizeof tmp) vx_fallo(linea, "La ruta es demasiado larga.");
    memcpy(tmp, ruta->s, (size_t)ruta->len + 1);
    for (char *p = tmp + 1; *p; p++) {
        if (*p == '/') { *p = 0; mkdir(tmp, 0755); *p = '/'; }
    }
    if (mkdir(tmp, 0755) != 0 && errno != EEXIST) vx_fallo(linea, "No pude crear la carpeta \"%s\": %s.", ruta->s, strerror(errno));
}

/* ── Procesos ────────────────────────────────────────────────────────────────────────────── */

/* Corre un programa (sin shell) y devuelve lo que escribe. `*codigo` recibe su código de salida. */
static vx_text *vx_corre(char *const argv[], int *codigo, bool capturar) {
    fflush(stdout);
    int tubo[2] = {-1, -1};
    posix_spawn_file_actions_t fa;
    posix_spawn_file_actions_init(&fa);
    if (capturar) {
        if (pipe(tubo) != 0) { *codigo = -1; return vx_text_c(""); }
        posix_spawn_file_actions_adddup2(&fa, tubo[1], 1);
        posix_spawn_file_actions_addclose(&fa, tubo[0]);
        posix_spawn_file_actions_addclose(&fa, tubo[1]);
    }
    pid_t pid;
    int r = posix_spawnp(&pid, argv[0], &fa, 0, argv, environ);
    posix_spawn_file_actions_destroy(&fa);
    vx_sb b; vx_sb_init(&b);
    if (capturar) {
        close(tubo[1]);
        if (r == 0) {
            char tmp[8192];
            ssize_t n;
            while ((n = read(tubo[0], tmp, sizeof tmp)) > 0) vx_sb_n(&b, tmp, n);
        }
        close(tubo[0]);
    }
    if (r != 0) { *codigo = 127; return vx_sb_fin(&b); }
    int st;
    while (waitpid(pid, &st, 0) < 0 && errno == EINTR) {}
    *codigo = WIFEXITED(st) ? WEXITSTATUS(st) : 128 + WTERMSIG(st);
    while (b.len > 0 && b.p[b.len - 1] == '\n') b.len--;
    return vx_sb_fin(&b);
}

static vx_text *vx_ejecuta(vx_text *cmd) {
    char *argv[] = {"/bin/sh", "-c", cmd->s, 0};
    int c;
    return vx_corre(argv, &c, true);
}

static int64_t vx_sistema(vx_text *cmd) {
    char *argv[] = {"/bin/sh", "-c", cmd->s, 0};
    int c;
    vx_release(vx_corre(argv, &c, false));
    return c;
}

static vx_list *vx_argumentos(void) {
    vx_list *l = vx_list_new(true, 8, vx_argc);
    for (int i = 1; i < vx_argc; i++) {
        vx_text *t = vx_text_c(vx_argv[i]);
        vx_list_push(l, (vx_val){.p = t});
        vx_release(t);
    }
    return l;
}

static vx_text *vx_entorno(vx_text *n) {
    const char *v = getenv(n->s);
    return vx_text_c(v ? v : "");
}

static __attribute__((noreturn)) void vx_sal(int64_t codigo) {
    fflush(stdout);
    exit((int)codigo);
}

/* ── Vortexine's ─────────────────────────────────────────────────────────────────────────── */

static void vx_notifica(vx_text *titulo, vx_text *cuerpo) {
    char *argv[] = {"notify-send", "-a", "Vex", titulo->s, cuerpo ? cuerpo->s : "", 0};
    int c;
    vx_release(vx_corre(argv, &c, true));
}

static vx_text *vx_hyprctl(vx_text *args) {
    /* Parte los argumentos por espacios (sin shell, así nada se interpreta de más). */
    char *copia = strdup(args->s);
    if (!copia) vx_sin_memoria();
    char *argv[64];
    int n = 0;
    argv[n++] = "hyprctl";
    for (char *p = strtok(copia, " \t"); p && n < 63; p = strtok(0, " \t")) argv[n++] = p;
    argv[n] = 0;
    int c;
    vx_text *t = vx_corre(argv, &c, true);
    free(copia);
    return t;
}

/* Saca el valor de "campo": del JSON de hyprctl (basta para lo que se usa). */
static vx_text *vx_json_campo(vx_text *json, const char *campo) {
    char clave[64];
    snprintf(clave, sizeof clave, "\"%s\":", campo);
    const char *p = strstr(json->s, clave);
    if (!p) return vx_text_c("");
    p += strlen(clave);
    while (*p == ' ') p++;
    if (*p == '"') {
        const char *q = ++p;
        while (*q && *q != '"') q++;
        return vx_text_n(p, q - p);
    }
    const char *q = p;
    while (*q && *q != ',' && *q != '\n' && *q != '}') q++;
    return vx_text_n(p, q - p);
}

static vx_text *vx_ventana_activa(void) {
    char *argv[] = {"hyprctl", "activewindow", "-j", 0};
    int c;
    vx_text *j = vx_corre(argv, &c, true);
    vx_text *r = vx_json_campo(j, "class");
    vx_release(j);
    return r;
}

static int64_t vx_espacio_actual(void) {
    char *argv[] = {"hyprctl", "activeworkspace", "-j", 0};
    int c;
    vx_text *j = vx_corre(argv, &c, true);
    vx_text *r = vx_json_campo(j, "id");
    int64_t n = strtoll(r->s, 0, 10);
    vx_release(j);
    vx_release(r);
    return n;
}

/* ── Arranque ────────────────────────────────────────────────────────────────────────────── */

static void vx_iniciar(int argc, char **argv) {
    vx_argc = argc;
    vx_argv = argv;
    vx_hilo_principal = pthread_self();
    vx_text_vacio = vx_text_lit("", 0);
    /* Una pila aparte para avisar con un mensaje claro si la recursión se desborda. */
    static char pila[65536];
    stack_t ss = {.ss_sp = pila, .ss_size = sizeof pila, .ss_flags = 0};
    sigaltstack(&ss, 0);
    struct sigaction sa;
    memset(&sa, 0, sizeof sa);
    sa.sa_handler = vx_pila_rota;
    sa.sa_flags = SA_ONSTACK;
    sigaction(SIGSEGV, &sa, 0);
}
