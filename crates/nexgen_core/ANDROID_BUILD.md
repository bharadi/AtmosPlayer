# Building `nexgen_core` for Android Studio (Kotlin + UniFFI)

`nexgen_core` compiles directly to Android NDK shared libraries (`libnexgen_core.so`) with UniFFI Kotlin bindings (`nexgen_core.kt`).

## 1. Prerequisites
```bash
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo install cargo-ndk
cargo install uniffi_bindgen --version 0.28.0
```

## 2. Build Android `.so` Libraries (`jniLibs/`)
Run from `nexgen_desktop_rust/`:
```bash
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o ../android/app/src/main/jniLibs build -p nexgen_core --release
```

## 3. Generate Kotlin UniFFI Bindings
```bash
cargo build -p nexgen_core --release
uniffi-bindgen generate --library target/release/nexgen_core.dll --language kotlin --out-dir ../android/app/src/main/java
```
*(On Linux/macOS, replace `nexgen_core.dll` with `libnexgen_core.so` / `libnexgen_core.dylib`.)*

## 4. Bundle Models in Android Studio
Copy into `app/src/main/assets/models/`:
- `models/deepfilternet3.onnx`
- `models/IRC_1002_C.bin`
