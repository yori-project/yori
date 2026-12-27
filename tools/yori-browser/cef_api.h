#pragma once
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "include/cef_api_hash.h"
#include "include/capi/cef_app_capi.h"
#include "include/capi/cef_browser_capi.h"
#include "include/capi/cef_client_capi.h"
#include "include/capi/cef_command_line_capi.h"
#include "include/capi/cef_display_handler_capi.h"
#include "include/capi/cef_life_span_handler_capi.h"
#include "include/capi/cef_load_handler_capi.h"
#include "include/capi/cef_render_handler_capi.h"
#include "include/capi/cef_request_context_capi.h"
#include "include/capi/cef_request_handler_capi.h"
#include "include/capi/cef_task_capi.h"

struct CefApi {
    const char* (*api_hash)(int, int) = nullptr;
    int (*execute_process)(const cef_main_args_t*, cef_app_t*, void*) = nullptr;
    int (*initialize)(const cef_main_args_t*, const cef_settings_t*, cef_app_t*, void*) = nullptr;
    int (*browser_host_create_browser)(const cef_window_info_t*, cef_client_t*, const cef_string_t*,
                                       const cef_browser_settings_t*, cef_dictionary_value_t*,
                                       cef_request_context_t*) = nullptr;
    cef_request_context_t* (*request_context_create)(const cef_request_context_settings_t*,
                                                     cef_request_context_handler_t*) = nullptr;
    void (*run_message_loop)(void) = nullptr;
    void (*quit_message_loop)(void) = nullptr;
    void (*shutdown)(void) = nullptr;
    int (*post_task)(cef_thread_id_t, cef_task_t*) = nullptr;
    int (*string_utf8_to_utf16)(const char*, size_t, cef_string_utf16_t*) = nullptr;
    int (*string_utf16_to_utf8)(const char16_t*, size_t, cef_string_utf8_t*) = nullptr;
    void (*string_utf16_clear)(cef_string_utf16_t*) = nullptr;
    void (*string_utf8_clear)(cef_string_utf8_t*) = nullptr;
    void (*string_userfree_utf16_free)(cef_string_userfree_utf16_t) = nullptr;
};

static CefApi g_cef;

#if defined(__APPLE__)
#include <dlfcn.h>
#include <libgen.h>
#include <limits.h>
#include <mach-o/dyld.h>

inline bool get_exec_dir(char* out, size_t cap) {
    uint32_t sz = 0;
    if (_NSGetExecutablePath(nullptr, &sz) != -1) return false;
    char* raw = (char*)malloc(sz);
    if (!raw) return false;
    bool ok = (_NSGetExecutablePath(raw, &sz) == 0);
    if (ok) {
        char resolved[PATH_MAX];
        const char* p = realpath(raw, resolved) ? resolved : raw;
        char copy[PATH_MAX];
        snprintf(copy, sizeof(copy), "%s", p);
        snprintf(out, cap, "%s", dirname(copy));
    }
    free(raw);
    return ok;
}

inline void* init_mac_sandbox(int argc, char** argv, void** out_lib) {
    char dir[PATH_MAX];
    if (!get_exec_dir(dir, sizeof(dir))) return nullptr;
    char path[PATH_MAX];
    snprintf(path, sizeof(path),
             "%s/../../../Chromium Embedded Framework.framework/Libraries/libcef_sandbox.dylib", dir);
    void* h = dlopen(path, RTLD_LAZY | RTLD_LOCAL | RTLD_FIRST);
    if (!h) {
        fprintf(stderr, "yori-browser: dlopen(%s): %s\n", path, dlerror());
        return nullptr;
    }
    auto fn = (void* (*)(int, char**))dlsym(h, "cef_sandbox_initialize");
    void* ctx = fn ? fn(argc, argv) : nullptr;
    if (!ctx) {
        dlclose(h);
        return nullptr;
    }
    *out_lib = h;
    return ctx;
}

inline void destroy_mac_sandbox(void* lib, void* ctx) {
    if (!lib || !ctx) return;
    auto fn = (void (*)(void*))dlsym(lib, "cef_sandbox_destroy");
    if (fn) fn(ctx);
    dlclose(lib);
}

inline bool load_cef_api(bool is_helper) {
    char dir[PATH_MAX];
    if (!get_exec_dir(dir, sizeof(dir))) return false;
    char path[PATH_MAX];
    if (is_helper) {
        snprintf(path, sizeof(path),
                 "%s/../../../Chromium Embedded Framework.framework/Chromium Embedded Framework", dir);
    } else {
        snprintf(path, sizeof(path),
                 "%s/../Frameworks/Chromium Embedded Framework.framework/Chromium Embedded Framework", dir);
    }
    void* h = dlopen(path, RTLD_LAZY | RTLD_LOCAL | RTLD_FIRST);
    if (!h) {
        fprintf(stderr, "yori-browser: dlopen(%s): %s\n", path, dlerror());
        return false;
    }
    #define SYM(field, name) do { *(void**)(&g_cef.field) = dlsym(h, name); if (!g_cef.field) { fprintf(stderr, "missing %s\n", name); return false; } } while (0)
    SYM(api_hash, "cef_api_hash");
    SYM(execute_process, "cef_execute_process");
    SYM(initialize, "cef_initialize");
    SYM(browser_host_create_browser, "cef_browser_host_create_browser");
    SYM(request_context_create, "cef_request_context_create_context");
    SYM(run_message_loop, "cef_run_message_loop");
    SYM(quit_message_loop, "cef_quit_message_loop");
    SYM(shutdown, "cef_shutdown");
    SYM(post_task, "cef_post_task");
    SYM(string_utf8_to_utf16, "cef_string_utf8_to_utf16");
    SYM(string_utf16_to_utf8, "cef_string_utf16_to_utf8");
    SYM(string_utf16_clear, "cef_string_utf16_clear");
    SYM(string_utf8_clear, "cef_string_utf8_clear");
    SYM(string_userfree_utf16_free, "cef_string_userfree_utf16_free");
    #undef SYM
    return true;
}
#else
inline bool load_cef_api(bool) {
    g_cef.api_hash = cef_api_hash;
    g_cef.execute_process = cef_execute_process;
    g_cef.initialize = cef_initialize;
    g_cef.browser_host_create_browser = cef_browser_host_create_browser;
    g_cef.request_context_create = cef_request_context_create_context;
    g_cef.run_message_loop = cef_run_message_loop;
    g_cef.quit_message_loop = cef_quit_message_loop;
    g_cef.shutdown = cef_shutdown;
    g_cef.post_task = cef_post_task;
    g_cef.string_utf8_to_utf16 = cef_string_utf8_to_utf16;
    g_cef.string_utf16_to_utf8 = cef_string_utf16_to_utf8;
    g_cef.string_utf16_clear = cef_string_utf16_clear;
    g_cef.string_utf8_clear = cef_string_utf8_clear;
    g_cef.string_userfree_utf16_free = cef_string_userfree_utf16_free;
    return true;
}
#endif
