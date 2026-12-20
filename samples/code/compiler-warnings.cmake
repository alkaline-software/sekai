# compiler-warnings.cmake
#
# A CMake module: include(HalcyonWarnings) then call
#   halcyon_enable_warnings(<target> [AS_ERRORS] [EXTRA <flag>...])
#
# Picks warning flags by compiler and language with generator expressions,
# so one call works for GCC, Clang, AppleClang and MSVC in single- and
# multi-config generators.

include_guard(GLOBAL)

#[[.rst:
HalcyonWarnings
---------------

.. command:: halcyon_enable_warnings

  Adds the project's warning flags to ``<target>``.  ``AS_ERRORS`` turns
  warnings into errors, except in third-party code built inside the tree.
#]]

set(_halcyon_gcc_like_warnings
    -Wall
    -Wextra
    -Wpedantic
    -Wshadow
    -Wconversion
    -Wsign-conversion
    -Wnull-dereference
    -Wdouble-promotion
    -Wformat=2
    -Wimplicit-fallthrough
)

set(_halcyon_gcc_only_warnings
    -Wduplicated-cond
    -Wduplicated-branches
    -Wlogical-op
    -Wuseless-cast
)

set(_halcyon_clang_only_warnings
    -Wmost
    -Wloop-analysis
    -Wcomma
    -Wunreachable-code-aggressive
)

set(_halcyon_msvc_warnings
    /W4
    /permissive-
    /w14242 # 'identifier': conversion, possible loss of data
    /w14254 # larger bit field assigned to a smaller one
    /w14263 # member function hides a virtual function
    /w14265 # class has virtual functions but no virtual destructor
    /w14287 # unsigned/negative constant mismatch
    /we4289 # loop control variable used outside the loop
    /w14296 # expression is always true or false
    /w14311 # pointer truncation
    /w14545 /w14546 /w14547 /w14549 /w14555
    /w14619 /w14640 /w14826 /w14905 /w14906 /w14928
    /utf-8
)

function(halcyon_enable_warnings target)
    cmake_parse_arguments(PARSE_ARGV 1 arg "AS_ERRORS" "" "EXTRA")

    if(NOT TARGET ${target})
        message(FATAL_ERROR "halcyon_enable_warnings: no target named '${target}'")
    endif()

    get_target_property(_type ${target} TYPE)
    if(_type STREQUAL "INTERFACE_LIBRARY")
        set(_scope INTERFACE)
    else()
        set(_scope PRIVATE)
    endif()

    set(_is_gcc     "$<OR:$<CXX_COMPILER_ID:GNU>,$<C_COMPILER_ID:GNU>>")
    set(_is_clang   "$<OR:$<CXX_COMPILER_ID:Clang,AppleClang>,$<C_COMPILER_ID:Clang,AppleClang>>")
    set(_is_msvc    "$<CXX_COMPILER_ID:MSVC>")
    set(_gcc_like   "$<OR:${_is_gcc},${_is_clang}>")

    target_compile_options(${target} ${_scope}
        "$<${_gcc_like}:${_halcyon_gcc_like_warnings}>"
        "$<${_is_gcc}:${_halcyon_gcc_only_warnings}>"
        "$<${_is_clang}:${_halcyon_clang_only_warnings}>"
        "$<${_is_msvc}:${_halcyon_msvc_warnings}>"
        # C++-only flags, kept out of C and Objective-C files:
        "$<$<AND:${_gcc_like},$<COMPILE_LANGUAGE:CXX>>:-Wold-style-cast;-Wnon-virtual-dtor;-Woverloaded-virtual>"
        ${arg_EXTRA}
    )

    if(arg_AS_ERRORS)
        get_target_property(_src_dir ${target} SOURCE_DIR)
        if(_src_dir MATCHES "/(third_party|_deps|vendor)/")
            message(VERBOSE "Not making warnings errors for vendored ${target}")
        else()
            target_compile_options(${target} ${_scope}
                $<$<AND:${_gcc_like},$<NOT:$<CONFIG:Debug>>>:-Werror>
                $<$<AND:${_is_msvc},$<NOT:$<CONFIG:Debug>>>:/WX>
            )
        endif()
    endif()

    # Record what was done, for `cmake --build . --target warnings-report`.
    set_property(TARGET ${target} APPEND PROPERTY HALCYON_WARNING_SETS
        "gcc-like" "$<$<BOOL:${arg_AS_ERRORS}>:as-errors>")
endfunction()

# A report target listing each target's warning sets, written at generate time.
function(halcyon_warnings_report)
    get_property(_modules GLOBAL PROPERTY HALCYON_MODULES)
    set(_lines "")
    foreach(_m IN LISTS _modules)
        string(APPEND _lines "halcyon_${_m}: $<TARGET_PROPERTY:halcyon_${_m},HALCYON_WARNING_SETS>\n")
    endforeach()
    file(GENERATE OUTPUT "${CMAKE_BINARY_DIR}/warnings-$<CONFIG>.txt" CONTENT "${_lines}")
    add_custom_target(warnings-report
        COMMAND ${CMAKE_COMMAND} -E cat "${CMAKE_BINARY_DIR}/warnings-$<CONFIG>.txt"
        COMMENT "Warning flags by target (${CMAKE_CXX_COMPILER_ID} ${CMAKE_CXX_COMPILER_VERSION})"
        VERBATIM
    )
endfunction()

# Escapes in quoted arguments: \" \\ \t \n \; and a literal ${} via \${
set(_halcyon_banner "Flags:\t\"warnings\"\\on;\nescaped \${HALCYON_NOT_EXPANDED} and \; semicolon")
if(CMAKE_MESSAGE_LOG_LEVEL STREQUAL "DEBUG")
    message(DEBUG "${_halcyon_banner}")
endif()

# Version checks with comparison operators
if(CMAKE_CXX_COMPILER_ID STREQUAL "GNU" AND CMAKE_CXX_COMPILER_VERSION VERSION_LESS 11)
    message(WARNING "GCC ${CMAKE_CXX_COMPILER_VERSION} is older than 11; some warnings are skipped.")
    list(REMOVE_ITEM _halcyon_gcc_only_warnings -Wduplicated-branches)
elseif(CMAKE_CXX_COMPILER_ID MATCHES "Clang$" AND NOT CMAKE_CXX_COMPILER_VERSION VERSION_GREATER_EQUAL 14.0)
    list(FILTER _halcyon_clang_only_warnings EXCLUDE REGEX "^-Wunreachable")
endif()

foreach(_lang IN ITEMS C CXX)
    if(CMAKE_${_lang}_COMPILER_LOADED)
        string(TOLOWER "${_lang}" _lower)
        message(STATUS "Warnings ready for ${_lower} (${CMAKE_${_lang}_COMPILER_ID})")
    endif()
endforeach()

unset(_lang)
unset(_lower)
