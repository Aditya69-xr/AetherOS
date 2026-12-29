/* Gxsink isolated micro-JS worker. Input page is read-only with a zero tail.
 * Only the output page and the exit trap are used. Never accept bytecode. */
#include <stdint.h>
#include <stddef.h>
#include <string.h>
#include "mquickjs.h"
#include "mqjs_stdlib.h"

static _Alignas(16) uint8_t heap[262144];
static unsigned budget = 32;
static _Noreturn void finish(size_t status) {
    __asm__ volatile ("int $0x80" : : "a"((size_t)1), "D"(status) : "memory");
    __builtin_trap();
}
static int interrupt(JSContext *ctx, void *opaque) {
    if (!--budget) finish(0);
    return 0;
}
__attribute__((section(".text._start"),noreturn))
void _start(const uint8_t *record, size_t size) {
    if (size <= 10 || size > 1034) finish(0);
    int page = !memcmp(record,"AETHERJS02",10);
    if (!page && (size > 106 || memcmp(record,"AETHERJS01",10))) finish(0);
    uint8_t *out = (uint8_t *)((uintptr_t)record - 4096);
    JSContext *ctx = JS_NewContext(heap, sizeof(heap), &js_stdlib);
    if (!ctx) finish(0);
    JS_SetInterruptHandler(ctx, interrupt);
    // Separate evaluations keep site source out of the bootstrap and readback.
    static const char init[] = "var document={body:{textContent:''}};";
    static const char readback[] = "document.body.textContent";
    if (page && JS_IsException(JS_Eval(ctx,init,sizeof(init)-1,"init",0))) finish(0);
    JSValue val = JS_Eval(ctx,(const char *)record+10,size-10,
                          page ? "page" : "local",JS_EVAL_RETVAL);
    if (JS_IsException(val)) finish(0);
    if (page) {
        val = JS_Eval(ctx,readback,sizeof(readback)-1,"result",JS_EVAL_RETVAL);
        if (JS_IsException(val)) finish(0);
    }
    JSCStringBuf buf;
    size_t len;
    const char *s = JS_ToCStringLen(ctx,&len,val,&buf);
    if (!s || len > 192) finish(0);
    for (size_t i=0; i<len; ++i) {
        if ((unsigned char)s[i] < 32 || (unsigned char)s[i] > 126) finish(0);
        out[i] = s[i];
    }
    finish(len+1);
}

// No host C runtime. The compiler supplies the other memory intrinsics.
_Noreturn void abort(void) { finish(0); }
int abs(int x) { return __builtin_abs(x); }
double copysign(double x, double y) { return __builtin_copysign(x,y); }
size_t strlen(const char *s) {
    size_t n=0;
    while (s[n]) n++;
    return n;
}
