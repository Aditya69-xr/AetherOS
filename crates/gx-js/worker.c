/* Gxsink isolated micro-JS worker. Input page is read-only with a zero tail.
 * Only the output page and the exit trap are used. Never accept bytecode. */
#include <stdint.h>
#include <stddef.h>
#include <string.h>
#include "mquickjs.h"
// Bind both dynamic compiler entry points to policy checks. Constructor
// aliases resolve to this same native function even via the prototype.
#define js_global_eval gx_eval
#define js_function_constructor gx_constructor
#include "mqjs_stdlib.h"
#undef js_global_eval
#undef js_function_constructor

static int website;
JSValue js_global_eval(JSContext *, JSValue *, int, JSValue *);
JSValue js_function_constructor(JSContext *, JSValue *, int, JSValue *);
JSValue gx_eval(JSContext *ctx, JSValue *receiver, int argc, JSValue *argv) {
    if (website) return JS_ThrowTypeError(ctx,"Dynamic code blocked");
    return js_global_eval(ctx,receiver,argc,argv);
}
JSValue gx_constructor(JSContext *ctx, JSValue *receiver, int argc, JSValue *argv) {
    if (website) return JS_ThrowTypeError(ctx,"Dynamic code blocked");
    return js_function_constructor(ctx,receiver,argc,argv);
}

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
    if (size <= 10 || size > 2059) finish(0);
    int page = !memcmp(record,"AETHERJS02",10);
    website=page;
    if (!page && (size > 106 || memcmp(record,"AETHERJS01",10))) finish(0);
    uint8_t *out = (uint8_t *)((uintptr_t)record - 4096);
    JSContext *ctx = JS_NewContext(heap, sizeof(heap), &js_stdlib);
    if (!ctx) finish(0);
    JS_SetInterruptHandler(ctx, interrupt);
    // Separate evaluations keep site source out of the bootstrap and readback.
    static const char init[] =
        "var window=globalThis;"
        "var document=(function(data){"
        "var parts=data.split('|'),nodes=[],i;"
        "for(i=0;i+2<parts.length;i+=3){"
        "nodes.push({tagName:parts[i].toUpperCase(),id:parts[i+1],textContent:parts[i+2]});}"
        "function byId(s){var j;for(j=0;j<nodes.length;j++){if(nodes[j].id===s)return nodes[j];}return null;}"
        "return {body:{children:nodes,textContent:null},getElementById:byId,"
        "querySelector:function(q){if(q==='body')return this.body;"
        "if(q.charAt(0)==='#')return byId(q.slice(1));"
        "var j;for(j=0;j<nodes.length;j++){if(nodes[j].tagName===q.toUpperCase())return nodes[j];}return null;}};"
        "})(gxRows);";
    static const char readback[] =
        "(function(b){if(b.textContent!==null)return b.textContent;"
        "var j,t=[];for(j=0;j<b.children.length;j++){t.push(b.children[j].textContent);}return t.join(' ');})(document.body)";
    const char *src=(const char *)record+10;
    size_t count=size-10;
    if (page) {
        size_t split=0;
        while (split<count && src[split]!=31) split++;
        size_t rows=split==count ? 0 : split;
        if (rows>1024) finish(0);
        JSValue data=JS_NewStringLen(ctx,src,rows);
        if (JS_IsException(data) || JS_IsException(JS_SetPropertyStr(ctx,JS_GetGlobalObject(ctx),"gxRows",data))) finish(0);
        if (split<count) {src+=split+1;count-=split+1;}
        if (!count || count>1024 || JS_IsException(JS_Eval(ctx,init,sizeof(init)-1,"init",0))) finish(0);
    }
    JSValue val = JS_Eval(ctx,src,count,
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
