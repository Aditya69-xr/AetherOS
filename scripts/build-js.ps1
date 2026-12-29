$ErrorActionPreference='Stop'
python -I -B -S scripts/verify-js.py
if($LASTEXITCODE){throw 'JavaScript source check failed'}
$env:ZIG_GLOBAL_CACHE_DIR="$pwd\target\zig-global"
$env:ZIG_LOCAL_CACHE_DIR="$pwd\target\zig-local"
$zig="$pwd\.tools\zig\ziglang\zig.exe"
$lib="$pwd/.tools/zig/ziglang/lib/libc"
$inputs=@("crates/gx-js/worker.c","vendor/mquickjs/mquickjs.c","vendor/mquickjs/libm.c","vendor/mquickjs/dtoa.c","vendor/mquickjs/cutils.c","$lib/musl/src/setjmp/x86_64/setjmp.s","$lib/musl/src/setjmp/x86_64/longjmp.s")
& $zig cc -target x86_64-freestanding -Os -ffreestanding -mno-red-zone -ffunction-sections -fdata-sections -fno-math-errno -fno-trapping-math -fno-builtin -fno-pic -mcmodel=large -nostdlib -std=gnu11 -D_GNU_SOURCE -Ivendor/mquickjs -Icrates/gx-js -isystem "$lib/include/x86_64-linux-musl" -isystem "$lib/include/generic-musl" '-Wl,--gc-sections' '-Wl,-T,crates/gx-tls/tls.ld' '-Wl,--build-id=none' -s @inputs -o target/gx-js *>target/gx-js.log
if($LASTEXITCODE){Get-Content target/gx-js.log -Tail 15;throw "JavaScript worker build failed"}
