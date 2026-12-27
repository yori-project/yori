#if defined(__APPLE__)
#import <Cocoa/Cocoa.h>
#endif

#include <atomic>
#include <iostream>
#include <string>
#include <thread>
#include <vector>
#include <unistd.h>

#include "tab_handlers.h"

static std::string g_proxy_url;
static std::string g_cache_root;
static int g_cdp_port = 0;

static void CEF_CALLBACK ref_add(cef_base_ref_counted_t* self) {
    auto* r = (std::atomic<int>*)((char*)self + self->size);
    r->fetch_add(1, std::memory_order_relaxed);
}
static int CEF_CALLBACK ref_has_one(cef_base_ref_counted_t* self) {
    auto* r = (std::atomic<int>*)((char*)self + self->size);
    return r->load(std::memory_order_acquire) == 1 ? 1 : 0;
}
static int CEF_CALLBACK ref_has_at_least_one(cef_base_ref_counted_t* self) {
    auto* r = (std::atomic<int>*)((char*)self + self->size);
    return r->load(std::memory_order_acquire) >= 1 ? 1 : 0;
}

static void create_tab(uint64_t id, const std::string& line) {
    if (g_tabs.count(id)) return;
    std::string url = "about:blank";
    json_get_string(line, "url", url);
    std::string locked_origin;
    json_get_string(line, "locked_origin", locked_origin);
    if (!origin_allowed(url, locked_origin)) url = "about:blank";
    std::string profile = "browse";
    json_get_string(line, "profile", profile);

    auto* t = new BrowserTab();
    t->id = id;
    t->shm.browser_id = id;
    t->width = (int)json_get_i64(line, "width", 800);
    t->height = (int)json_get_i64(line, "height", 600);
    t->scale = (float)json_get_f64(line, "scale", 1.0);
    t->url = url;
    t->locked_origin = locked_origin;
    wire_tab_handlers(t);

    cef_request_context_t* rc = nullptr;
    if (profile == "preview") {
        cef_request_context_settings_t rcs = {};
        rcs.size = sizeof(rcs);
        rc = g_cef.request_context_create(&rcs, nullptr);
    }

    cef_window_info_t wi = {};
    wi.size = sizeof(wi);
    wi.windowless_rendering_enabled = 1;
    wi.shared_texture_enabled = 0;

    cef_browser_settings_t bs = {};
    bs.size = sizeof(bs);
    bs.windowless_frame_rate = 60;

    cef_string_t cu = {};
    g_cef.string_utf8_to_utf16(url.data(), url.size(), &cu);
    // `cef_browser_host_create_browser` adopts `rc`'s refcount in the CEF C API.
    int created = g_cef.browser_host_create_browser(&wi, &t->client, &cu, &bs, nullptr, rc);
    g_cef.string_utf16_clear(&cu);
    if (!created) {
        g_by_handler.erase(&t->client);
        g_by_handler.erase(&t->render);
        g_by_handler.erase(&t->life);
        g_by_handler.erase(&t->load);
        g_by_handler.erase(&t->display);
        g_by_handler.erase(&t->request);
        g_tabs.erase(id);
        delete t;
        char out[96];
        snprintf(out, sizeof(out), "{\"ev\":\"closed\",\"id\":%llu}", (unsigned long long)id);
        emit_json(out);
    }
}

static void dispatch_edit(BrowserTab* t, const std::string& line) {
    std::string cmd;
    if (!json_get_string(line, "command", cmd)) return;
    cef_frame_t* frame = t->browser->get_focused_frame(t->browser);
    if (!frame) frame = t->browser->get_main_frame(t->browser);
    if (!frame) return;
    if (cmd == "select_all") frame->select_all(frame);
    else if (cmd == "copy") frame->copy(frame);
    else if (cmd == "cut") frame->cut(frame);
    else if (cmd == "paste") frame->paste(frame);
    else if (cmd == "undo") frame->undo(frame);
    else if (cmd == "redo") frame->redo(frame);
    else if (cmd == "delete") frame->del(frame);
    frame->base.release(&frame->base);
}

static void dispatch_input(BrowserTab* t, cef_browser_host_t* host, const std::string& op, const std::string& line) {
    if (op == "edit") {
        dispatch_edit(t, line);
    } else if (op == "mouse_move") {
        cef_mouse_event_t ev = { (int)json_get_i64(line, "x"), (int)json_get_i64(line, "y"),
                                 (uint32_t)json_get_i64(line, "mods") };
        host->send_mouse_move_event(host, &ev, json_get_bool(line, "leave", false) ? 1 : 0);
    } else if (op == "mouse_button") {
        cef_mouse_event_t ev = { (int)json_get_i64(line, "x"), (int)json_get_i64(line, "y"),
                                 (uint32_t)json_get_i64(line, "mods") };
        int btn = (int)json_get_i64(line, "button", 0);
        cef_mouse_button_type_t mbt = btn == 1 ? MBT_MIDDLE : (btn == 2 ? MBT_RIGHT : MBT_LEFT);
        host->send_mouse_click_event(host, &ev, mbt, json_get_bool(line, "up", false) ? 1 : 0,
                                     (int)json_get_i64(line, "clicks", 1));
    } else if (op == "mouse_wheel") {
        cef_mouse_event_t ev = { (int)json_get_i64(line, "x"), (int)json_get_i64(line, "y"),
                                 (uint32_t)json_get_i64(line, "mods") };
        host->send_mouse_wheel_event(host, &ev, (int)json_get_i64(line, "dx"), (int)json_get_i64(line, "dy"));
    } else if (op == "key") {
        std::string kind;
        json_get_string(line, "kind", kind);
        cef_key_event_t ke = {};
        ke.size = sizeof(ke);
        ke.type = kind == "up" ? KEYEVENT_KEYUP : (kind == "char" ? KEYEVENT_CHAR : KEYEVENT_RAWKEYDOWN);
        ke.windows_key_code = (int)json_get_i64(line, "key_code");
        ke.native_key_code = (int)json_get_i64(line, "native_key_code");
        ke.character = (char16_t)json_get_i64(line, "char_code");
        int64_t unmod = json_get_i64(line, "unmodified_char", -1);
        ke.unmodified_character = unmod >= 0 ? (char16_t)unmod : ke.character;
        ke.modifiers = (uint32_t)json_get_i64(line, "mods");
        ke.is_system_key = 0;
        host->send_key_event(host, &ke);
    } else if (op == "ime_commit") {
        std::string txt;
        if (json_get_string(line, "text", txt)) {
            cef_string_t cs = {};
            g_cef.string_utf8_to_utf16(txt.data(), txt.size(), &cs);
            cef_range_t repl = { UINT32_MAX, UINT32_MAX };
            host->ime_commit_text(host, &cs, &repl, 0);
            g_cef.string_utf16_clear(&cs);
        }
    } else if (op == "resize") {
        t->width = (int)json_get_i64(line, "width", t->width);
        t->height = (int)json_get_i64(line, "height", t->height);
        t->scale = (float)json_get_f64(line, "scale", t->scale);
        host->notify_screen_info_changed(host);
        host->was_resized(host);
    } else if (op == "focus") {
        host->set_focus(host, json_get_bool(line, "focused", true) ? 1 : 0);
    }
}

static void handle_command_on_ui(const std::string& line) {
    std::string op;
    if (!json_get_string(line, "op", op)) return;
    uint64_t id = (uint64_t)json_get_i64(line, "id", 0);

    if (op == "quit") {
        g_quitting = true;
        if (g_tabs.empty()) {
            g_cef.quit_message_loop();
            return;
        }
        std::vector<BrowserTab*> copy;
        for (auto& kv : g_tabs) copy.push_back(kv.second);
        for (BrowserTab* t : copy) {
            if (t->browser) {
                cef_browser_host_t* h = t->browser->get_host(t->browser);
                if (h) {
                    h->close_browser(h, 1);
                    h->base.release(&h->base);
                }
            } else {
                t->pending_close = true;
            }
        }
        return;
    }

    if (op == "create") {
        create_tab(id, line);
        return;
    }

    auto it = g_tabs.find(id);
    if (it == g_tabs.end()) return;
    BrowserTab* t = it->second;
    if (!t->browser) {
        if (op == "close") t->pending_close = true;
        return;
    }
    cef_browser_host_t* host = t->browser->get_host(t->browser);
    if (!host) return;

    if (op == "navigate") {
        std::string url;
        if (json_get_string(line, "url", url) && origin_allowed(url, t->locked_origin)) {
            cef_frame_t* main = t->browser->get_main_frame(t->browser);
            if (main) {
                cef_string_t cu = {};
                g_cef.string_utf8_to_utf16(url.data(), url.size(), &cu);
                main->load_url(main, &cu);
                g_cef.string_utf16_clear(&cu);
                main->base.release(&main->base);
            }
        }
    } else if (op == "reload") {
        t->browser->reload(t->browser);
    } else if (op == "back") {
        if (t->browser->can_go_back(t->browser)) t->browser->go_back(t->browser);
    } else if (op == "forward") {
        if (t->browser->can_go_forward(t->browser)) t->browser->go_forward(t->browser);
    } else if (op == "close") {
        host->close_browser(host, 1);
    } else {
        dispatch_input(t, host, op, line);
    }
    host->base.release(&host->base);
}

struct CmdTask {
    cef_task_t task;
    std::atomic<int> refs{1};
    std::string line;
};

static int CEF_CALLBACK cmd_rel(cef_base_ref_counted_t* self) {
    auto* c = (CmdTask*)self;
    if (c->refs.fetch_sub(1, std::memory_order_acq_rel) == 1) {
        delete c;
        return 1;
    }
    return 0;
}

static void CEF_CALLBACK cmd_exec(cef_task_t* self) {
    auto* c = (CmdTask*)self;
    handle_command_on_ui(c->line);
}

static void post_cmd(std::string line) {
    auto* c = new CmdTask();
    c->task.base.size = sizeof(cef_task_t);
    c->task.base.add_ref = ref_add;
    c->task.base.release = cmd_rel;
    c->task.base.has_one_ref = ref_has_one;
    c->task.base.has_at_least_one_ref = ref_has_at_least_one;
    c->task.execute = cmd_exec;
    c->line = std::move(line);
    g_cef.post_task(TID_UI, &c->task);
}

static void CEF_CALLBACK app_cmd_line(cef_app_t*, const cef_string_t*, cef_command_line_t* cmd) {
    if (!g_proxy_url.empty()) {
        cef_string_t k = {}, v = {};
        g_cef.string_utf8_to_utf16("proxy-server", 12, &k);
        g_cef.string_utf8_to_utf16(g_proxy_url.data(), g_proxy_url.size(), &v);
        cmd->append_switch_with_value(cmd, &k, &v);
        g_cef.string_utf16_clear(&k);
        g_cef.string_utf16_clear(&v);

        g_cef.string_utf8_to_utf16("proxy-bypass-list", 17, &k);
        g_cef.string_utf8_to_utf16("<-loopback>", 11, &v);
        cmd->append_switch_with_value(cmd, &k, &v);
        g_cef.string_utf16_clear(&k);
        g_cef.string_utf16_clear(&v);
    }
}
static cef_app_t g_app = {};

int main(int argc, char** argv) {
    bool is_helper = false;
    for (int i = 1; i < argc; ++i) {
        if (strncmp(argv[i], "--type=", 7) == 0) is_helper = true;
        else if (strncmp(argv[i], "--yori-proxy=", 13) == 0) g_proxy_url = argv[i] + 13;
        else if (strncmp(argv[i], "--yori-cache=", 13) == 0) g_cache_root = argv[i] + 13;
        else if (strncmp(argv[i], "--yori-cdp-port=", 16) == 0) g_cdp_port = atoi(argv[i] + 16);
    }

    cef_main_args_t ma = { argc, argv };
#if defined(__APPLE__)
    if (is_helper) {
        void* sb_lib = nullptr;
        void* sb_ctx = init_mac_sandbox(argc, argv, &sb_lib);
        if (!sb_ctx) return 1;
        if (!load_cef_api(true)) {
            destroy_mac_sandbox(sb_lib, sb_ctx);
            return 1;
        }
        g_cef.api_hash(CEF_API_VERSION, 0);
        int rc = g_cef.execute_process(&ma, nullptr, nullptr);
        destroy_mac_sandbox(sb_lib, sb_ctx);
        return rc;
    }
    if (!load_cef_api(false)) return 1;
    g_cef.api_hash(CEF_API_VERSION, 0);
#else
    if (!load_cef_api(is_helper)) return 1;
    g_cef.api_hash(CEF_API_VERSION, 0);
    init_static_base(&g_app.base, sizeof(g_app));
    g_app.on_before_command_line_processing = app_cmd_line;
    int rc = g_cef.execute_process(&ma, &g_app, nullptr);
    if (rc >= 0) return rc;
#endif

#if defined(__APPLE__)
    @autoreleasepool {
        [NSApplication sharedApplication];
#endif
        init_static_base(&g_app.base, sizeof(g_app));
        g_app.on_before_command_line_processing = app_cmd_line;
        cef_settings_t settings = {};
        settings.size = sizeof(settings);
        settings.windowless_rendering_enabled = 1;
        settings.no_sandbox = 0;
        settings.log_severity = LOGSEVERITY_WARNING;
        if (g_cdp_port >= 1024 && g_cdp_port <= 65535) {
            settings.remote_debugging_port = g_cdp_port;
        }
        if (!g_cache_root.empty()) {
            g_cef.string_utf8_to_utf16(g_cache_root.data(), g_cache_root.size(), &settings.root_cache_path);
        }
        if (!g_cef.initialize(&ma, &settings, &g_app, nullptr)) {
            fprintf(stderr, "yori-browser: cef_initialize failed\n");
            return 2;
        }
        emit_json("{\"ev\":\"ready\",\"version\":\"156.0.35\"}");

        std::thread reader([]() {
            std::string line;
            while (std::getline(std::cin, line)) {
                if (!line.empty()) post_cmd(std::move(line));
            }
            post_cmd("{\"op\":\"quit\"}");
        });

        g_cef.run_message_loop();
        reader.detach();
        g_cef.shutdown();
#if defined(__APPLE__)
    }
#endif
    return 0;
}
