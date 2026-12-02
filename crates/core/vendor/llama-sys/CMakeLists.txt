# llama.cpp (on the ggml transcribe-cpp-sys installed) and the shim over its public API, built together for
# llama-shim-sys.
cmake_minimum_required(VERSION 3.18)
project(llama_shim C CXX)

set(LLAMA_SOURCE "${CMAKE_CURRENT_SOURCE_DIR}/../llama.cpp")
add_subdirectory(${LLAMA_SOURCE} llama)

add_library(llama-shim STATIC shim/llama_shim.cpp)
target_link_libraries(llama-shim PRIVATE llama-common mtmd)
target_compile_features(llama-shim PRIVATE cxx_std_17)
