# Tes lalu bangun libmesh3d.so untuk HP 64-bit dan 32-bit
set -e
NDK=${ANDROID_NDK_LATEST_HOME:-$ANDROID_NDK_HOME}
TC=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$TC/aarch64-linux-android21-clang
export CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER=$TC/armv7a-linux-androideabi21-clang
export CC_aarch64_linux_android=$TC/aarch64-linux-android21-clang
export CC_armv7_linux_androideabi=$TC/armv7a-linux-androideabi21-clang
export AR_aarch64_linux_android=$TC/llvm-ar
export AR_armv7_linux_androideabi=$TC/llvm-ar
rustup target add aarch64-linux-android armv7-linux-androideabi
cargo test --manifest-path core/Cargo.toml
for p in aarch64-linux-android:arm64-v8a armv7-linux-androideabi:armeabi-v7a; do
  cargo build --release --manifest-path core/Cargo.toml --target ${p%:*}
  mkdir -p bin/lib/${p#*:}
  cp core/target/${p%:*}/release/libmesh3d.so bin/lib/${p#*:}/
done
