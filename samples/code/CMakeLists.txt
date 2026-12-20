# CMakeLists.txt for Halcyon, a fictional cross-platform audio sampler.
#
# Exercises: generator expressions nested three deep, bracket arguments and
# bracket comments, list operations, functions with cmake_parse_arguments,
# FetchContent, install/export, presets-friendly options, and per-system code.

cmake_minimum_required(VERSION 3.25...3.30)

#[[
  A bracket comment. It can hold anything, even ${NOT_EXPANDED} and "quotes",
  and ends only at the matching close bracket.
]]

#[==[
  A bracket comment with equals signs: ]] does not end it, and [[ nests nothing.
]==]

project(Halcyon
    VERSION 2.4.1
    DESCRIPTION "Sampler and looper: サンプラー, 采样器"
    HOMEPAGE_URL "https://halcyon.example.org"
    LANGUAGES C CXX
)

list(APPEND CMAKE_MODULE_PATH "${CMAKE_CURRENT_SOURCE_DIR}/cmake")
include(compiler-warnings)
include(GNUInstallDirs)
include(CMakePackageConfigHelpers)
include(FetchContent)

# ----------------------------------------------------------------------------
# Options
# ----------------------------------------------------------------------------
option(HALCYON_BUILD_TESTS     "Build the unit tests"          ON)
option(HALCYON_BUILD_PLUGINS   "Build the VST3 and AU plugins" OFF)
option(HALCYON_USE_SANITIZERS  "Build with ASan and UBSan"     OFF)
set(HALCYON_MAX_VOICES 64 CACHE STRING "Polyphony limit")
set_property(CACHE HALCYON_MAX_VOICES PROPERTY STRINGS 16 32 64 128)

if(NOT CMAKE_BUILD_TYPE AND NOT CMAKE_CONFIGURATION_TYPES)
    set(CMAKE_BUILD_TYPE RelWithDebInfo CACHE STRING "Build type" FORCE)
    message(STATUS "No build type given; using ${CMAKE_BUILD_TYPE}")
endif()

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)

# ----------------------------------------------------------------------------
# Dependencies
# ----------------------------------------------------------------------------
FetchContent_Declare(
    fmt
    GIT_REPOSITORY https://github.com/fmtlib/fmt.git
    GIT_TAG        10.2.1
    GIT_SHALLOW    TRUE
    FIND_PACKAGE_ARGS 10
)
FetchContent_Declare(
    Catch2
    URL      https://github.com/catchorg/Catch2/archive/refs/tags/v3.5.4.tar.gz
    URL_HASH SHA256=b7754b711242c167d8f60b890695347f90a1ebc95949a045385114165d606dbb
)
FetchContent_MakeAvailable(fmt)

find_package(Threads REQUIRED)
find_package(PkgConfig)
if(PkgConfig_FOUND)
    pkg_check_modules(SNDFILE IMPORTED_TARGET sndfile>=1.2)
endif()

# ----------------------------------------------------------------------------
# A helper: halcyon_add_module(<name> SOURCES ... [DEPENDS ...] [DEFINES ...])
# ----------------------------------------------------------------------------
function(halcyon_add_module name)
    set(options HEADER_ONLY)
    set(one_value PREFIX)
    set(multi_value SOURCES DEPENDS DEFINES)
    cmake_parse_arguments(PARSE_ARGV 1 arg "${options}" "${one_value}" "${multi_value}")

    if(arg_UNPARSED_ARGUMENTS)
        message(FATAL_ERROR "halcyon_add_module(${name}): unknown arguments: ${arg_UNPARSED_ARGUMENTS}")
    endif()

    if(arg_HEADER_ONLY)
        add_library(halcyon_${name} INTERFACE)
        set(scope INTERFACE)
    else()
        add_library(halcyon_${name} STATIC ${arg_SOURCES})
        set(scope PUBLIC)
        halcyon_enable_warnings(halcyon_${name})
    endif()
    add_library(Halcyon::${name} ALIAS halcyon_${name})

    target_include_directories(halcyon_${name} ${scope}
        $<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/include>
        $<INSTALL_INTERFACE:${CMAKE_INSTALL_INCLUDEDIR}>
    )
    target_link_libraries(halcyon_${name} ${scope} ${arg_DEPENDS})
    target_compile_definitions(halcyon_${name} ${scope}
        HALCYON_MAX_VOICES=${HALCYON_MAX_VOICES}
        ${arg_DEFINES}
        $<$<CONFIG:Debug>:HALCYON_DEBUG=1>
        $<$<AND:$<CXX_COMPILER_ID:MSVC>,$<NOT:$<CONFIG:Debug>>>:_SECURE_SCL=0>
    )
    set_property(GLOBAL APPEND PROPERTY HALCYON_MODULES ${name})
endfunction()

halcyon_add_module(dsp
    SOURCES src/dsp/biquad.cpp src/dsp/resampler.cpp src/dsp/envelope.cpp
    DEPENDS fmt::fmt Threads::Threads
)
halcyon_add_module(io
    SOURCES src/io/wav_reader.cpp src/io/flac_reader.cpp
    DEPENDS Halcyon::dsp $<$<TARGET_EXISTS:PkgConfig::SNDFILE>:PkgConfig::SNDFILE>
    DEFINES $<$<TARGET_EXISTS:PkgConfig::SNDFILE>:HALCYON_HAVE_SNDFILE>
)
halcyon_add_module(core HEADER_ONLY)

# ----------------------------------------------------------------------------
# The app, with per-system sources
# ----------------------------------------------------------------------------
set(app_sources src/app/main.cpp src/app/engine.cpp src/app/ui.cpp)
if(APPLE)
    list(APPEND app_sources src/app/platform_mac.mm)
    enable_language(OBJCXX)
elseif(WIN32)
    list(APPEND app_sources src/app/platform_win.cpp res/halcyon.rc)
else()
    list(APPEND app_sources src/app/platform_linux.cpp)
endif()
list(SORT app_sources)
list(REMOVE_DUPLICATES app_sources)

add_executable(halcyon ${app_sources})
target_link_libraries(halcyon PRIVATE Halcyon::dsp Halcyon::io Halcyon::core
    "$<$<PLATFORM_ID:Darwin>:-framework CoreAudio;-framework AudioToolbox>"
    $<$<PLATFORM_ID:Windows>:winmm ole32>
    $<$<PLATFORM_ID:Linux>:asound>
)
set_target_properties(halcyon PROPERTIES
    OUTPUT_NAME            "Halcyon"
    MACOSX_BUNDLE          $<BOOL:${APPLE}>
    WIN32_EXECUTABLE       $<BOOL:${WIN32}>
    MACOSX_BUNDLE_GUI_IDENTIFIER org.example.halcyon
    MACOSX_BUNDLE_SHORT_VERSION_STRING ${PROJECT_VERSION}
)

if(HALCYON_USE_SANITIZERS AND NOT MSVC)
    foreach(tgt IN ITEMS halcyon halcyon_dsp halcyon_io)
        target_compile_options(${tgt} PRIVATE -fsanitize=address,undefined -fno-omit-frame-pointer)
        target_link_options(${tgt} PRIVATE -fsanitize=address,undefined)
    endforeach()
endif()

# A generated header from a bracket argument: nothing inside is expanded
# except @VARS@ by configure_file.
file(WRITE "${CMAKE_CURRENT_BINARY_DIR}/version.h.in" [=[
#pragma once
#define HALCYON_VERSION "@PROJECT_VERSION@"
#define HALCYON_GREETING "Hello, 世界! ${not_a_cmake_var} ]] still inside"
]=])
configure_file("${CMAKE_CURRENT_BINARY_DIR}/version.h.in" "${CMAKE_CURRENT_BINARY_DIR}/include/halcyon/version.h" @ONLY)
target_include_directories(halcyon PRIVATE "${CMAKE_CURRENT_BINARY_DIR}/include")

# String and regex work
string(TIMESTAMP build_date "%Y-%m-%d" UTC)
string(REGEX REPLACE "^([0-9]+)\\.([0-9]+).*$" "\\1\\2" short_version "${PROJECT_VERSION}")
string(REGEX MATCHALL "[A-Za-z_][A-Za-z0-9_]*" words "a1 b_2 3c (d4)")
string(JSON voices_json SET "{}" "voices" "${HALCYON_MAX_VOICES}")
message(STATUS "Halcyon ${PROJECT_VERSION} (${short_version}), built ${build_date}; ${voices_json}")

# ----------------------------------------------------------------------------
# Tests
# ----------------------------------------------------------------------------
if(HALCYON_BUILD_TESTS)
    enable_testing()
    FetchContent_MakeAvailable(Catch2)
    file(GLOB_RECURSE test_sources CONFIGURE_DEPENDS tests/*_test.cpp)
    add_executable(halcyon_tests ${test_sources})
    target_link_libraries(halcyon_tests PRIVATE Halcyon::dsp Halcyon::io Catch2::Catch2WithMain)
    include(Catch)
    catch_discover_tests(halcyon_tests
        PROPERTIES ENVIRONMENT "HALCYON_DATA=${CMAKE_CURRENT_SOURCE_DIR}/tests/data;LC_ALL=C.UTF-8"
    )
    add_test(NAME cli_version COMMAND halcyon --version)
    set_tests_properties(cli_version PROPERTIES PASS_REGULAR_EXPRESSION "^Halcyon [0-9]+\\.[0-9]+\\.[0-9]+")
endif()

# ----------------------------------------------------------------------------
# Install and package config
# ----------------------------------------------------------------------------
install(TARGETS halcyon_dsp halcyon_io halcyon_core EXPORT HalcyonTargets
    ARCHIVE DESTINATION ${CMAKE_INSTALL_LIBDIR}
    LIBRARY DESTINATION ${CMAKE_INSTALL_LIBDIR}
    INCLUDES DESTINATION ${CMAKE_INSTALL_INCLUDEDIR}
)
install(TARGETS halcyon BUNDLE DESTINATION . RUNTIME DESTINATION ${CMAKE_INSTALL_BINDIR})
install(DIRECTORY include/ DESTINATION ${CMAKE_INSTALL_INCLUDEDIR} FILES_MATCHING PATTERN "*.hpp")
install(EXPORT HalcyonTargets NAMESPACE Halcyon:: DESTINATION ${CMAKE_INSTALL_LIBDIR}/cmake/Halcyon)

write_basic_package_version_file(
    "${CMAKE_CURRENT_BINARY_DIR}/HalcyonConfigVersion.cmake"
    COMPATIBILITY SameMajorVersion
)

get_property(all_modules GLOBAL PROPERTY HALCYON_MODULES)
list(JOIN all_modules ", " module_list)
message(STATUS "Modules: ${module_list}")
