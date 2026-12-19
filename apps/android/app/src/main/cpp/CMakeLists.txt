cmake_minimum_required(VERSION 3.22)
project(podlist_audio C)
set(ROOT ${CMAKE_CURRENT_SOURCE_DIR}/../../../../../..)
set(RUST_SRC ${ROOT}/packages/audio/src)
set(target_arm64-v8a aarch64-linux-android)
set(target_armeabi-v7a armv7-linux-androideabi)
set(target_x86 i686-linux-android)
set(target_x86_64 x86_64-linux-android)
set(archive ${CMAKE_CURRENT_BINARY_DIR}/libpodlist_dsp.a)
find_program(RUSTC rustc HINTS "$ENV{HOME}/.cargo/bin" REQUIRED NO_CMAKE_FIND_ROOT_PATH)
add_custom_command(OUTPUT ${archive}
    COMMAND ${RUSTC} +stable --edition=2021 --target ${target_${ANDROID_ABI}}
        --crate-name podlist_dsp --crate-type staticlib -C opt-level=3 -C panic=abort
        ${RUST_SRC}/lib.rs -o ${archive}
    DEPENDS ${RUST_SRC}/lib.rs ${RUST_SRC}/dsp.rs ${RUST_SRC}/timing.rs ${RUST_SRC}/map.rs VERBATIM)
add_custom_target(podlist_dsp DEPENDS ${archive})
add_library(podlist_audio SHARED AudioBridge.c)
add_dependencies(podlist_audio podlist_dsp)
target_include_directories(podlist_audio PRIVATE ${ROOT}/apps/apple/Sources/PodListAudio/include)
target_compile_options(podlist_audio PRIVATE -O3 -Wall -Werror)
target_link_options(podlist_audio PRIVATE "-Wl,-z,max-page-size=16384" "-Wl,--exclude-libs,ALL")
target_link_libraries(podlist_audio ${archive} m dl log)
