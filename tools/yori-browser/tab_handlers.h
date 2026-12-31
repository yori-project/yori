#pragma once
#include <atomic>
#include <map>
#include <mutex>
#include <string>

#include "cef_api.h"
#include "frame_shm.h"
#include "json_cmd.h"

static std::mutex g_out_mu;
static bool g_quitting = false;

inline void emit_json(const std::string& json) {
    std::lock_guard<std::mutex> lk(g_out_mu);
    fwrite(json.data(), 1, json.size(), stdout);
    fputc('\n', stdout);
    fflush(stdout);
}

inline std::string from_cef_str(const cef_string_t* s) {
    if (!s || !s->str || s->length == 0) return {};
    cef_string_utf8_t u8 = {};
    g_cef.string_utf16_to_utf8(s->str, s->length, &u8);
    std::string out(u8.str ? u8.str : "", u8.length);
    g_cef.string_utf8_clear(&u8);
    return out;
}

inline bool url_allowed(const std::string& url) {
    return url == "about:blank" || url.rfind("http://", 0) == 0 || url.rfind("https://", 0) == 0;
}

inline bool origin_allowed(const std::string& url, const std::string& locked_origin) {
    if (!url_allowed(url)) return false;
    if (locked_origin.empty() || url == "about:blank") return true;
    if (url.size() < locked_origin.size()) return false;
    if (url.compare(0, locked_origin.size(), locked_origin) != 0) return false;
    if (url.size() == locked_origin.size()) return true;
    char next = url[locked_origin.size()];
    return next == '/' || next == '?' || next == '#';
}

inline void CEF_CALLBACK static_add(cef_base_ref_counted_t*) {}
inline int CEF_CALLBACK static_rel(cef_base_ref_counted_t*) { return 0; }
inline int CEF_CALLBACK static_one(cef_base_ref_counted_t*) { return 1; }

inline void init_static_base(cef_base_ref_counted_t* b, size_t sz) {
    b->size = sz;
    b->add_ref = static_add;
    b->release = static_rel;
    b->has_one_ref = static_one;
    b->has_at_least_one_ref = static_one;
}

struct BrowserTab {
    uint64_t id = 0;
    int width = 800;
    int height = 600;
    float scale = 1.0f;
    std::string url;
    std::string locked_origin;
    std::string title;
    bool loading = false;
    bool can_back = false;
    bool can_forward = false;
    bool pending_close = false;
    cef_browser_t* browser = nullptr;
    FrameShm shm;

    cef_client_t client = {};
    cef_render_handler_t render = {};
    cef_life_span_handler_t life = {};
    cef_load_handler_t load = {};
    cef_display_handler_t display = {};
    cef_request_handler_t request = {};

    void emit_state() const {
        char buf[256];
        snprintf(buf, sizeof(buf),
                 "{\"ev\":\"state\",\"id\":%llu,\"loading\":%s,\"back\":%s,\"forward\":%s,",
                 (unsigned long long)id, loading ? "true" : "false",
                 can_back ? "true" : "false", can_forward ? "true" : "false");
        std::string msg = buf;
        msg += "\"url\":\"" + json_escape(url) + "\",\"title\":\"" + json_escape(title) + "\"}";
        emit_json(msg);
    }
};

static std::map<uint64_t, BrowserTab*> g_tabs;
static std::map<void*, BrowserTab*> g_by_handler;

inline BrowserTab* tab_from(void* h) {
    auto it = g_by_handler.find(h);
    return it == g_by_handler.end() ? nullptr : it->second;
}

inline void CEF_CALLBACK rh_view_rect(cef_render_handler_t* self, cef_browser_t*, cef_rect_t* rect) {
    BrowserTab* t = tab_from(self);
    rect->x = 0;
    rect->y = 0;
    rect->width = t && t->width > 0 ? t->width : 800;
    rect->height = t && t->height > 0 ? t->height : 600;
}

inline int CEF_CALLBACK rh_screen_info(cef_render_handler_t* self, cef_browser_t*, cef_screen_info_t* info) {
    BrowserTab* t = tab_from(self);
    float sc = t && t->scale > 0.25f ? t->scale : 1.0f;
    int w = t && t->width > 0 ? t->width : 800;
    int h = t && t->height > 0 ? t->height : 600;
    info->device_scale_factor = sc;
    info->depth = 24;
    info->depth_per_component = 8;
    info->is_monochrome = 0;
    info->rect = { 0, 0, w, h };
    info->available_rect = { 0, 0, w, h };
    return 1;
}

inline void CEF_CALLBACK rh_popup_show(cef_render_handler_t* self, cef_browser_t*, int show) {
    BrowserTab* t = tab_from(self);
    if (!t) return;
    t->shm.popup_show = show != 0;
    std::string shm_name;
    uint64_t seq = 0;
    if (!t->shm.popup_show && t->shm.write_composited(t->scale, shm_name, seq)) {
        std::string esc_shm = json_escape(shm_name);
        char buf[384];
        snprintf(buf, sizeof(buf),
                 "{\"ev\":\"frame\",\"id\":%llu,\"width\":%d,\"height\":%d,\"shm\":\"%s\",\"seq\":%llu}",
                 (unsigned long long)t->id, t->shm.view_w, t->shm.view_h, esc_shm.c_str(),
                 (unsigned long long)seq);
        emit_json(buf);
    }
}

inline void CEF_CALLBACK rh_popup_size(cef_render_handler_t* self, cef_browser_t*, const cef_rect_t* r) {
    BrowserTab* t = tab_from(self);
    if (!t || !r) return;
    t->shm.popup_x = r->x;
    t->shm.popup_y = r->y;
}

inline void CEF_CALLBACK rh_paint(cef_render_handler_t* self, cef_browser_t*, cef_paint_element_type_t type,
                                  size_t, cef_rect_t const*, const void* buf, int w, int h) {
    BrowserTab* t = tab_from(self);
    if (!t || !buf || w <= 0 || h <= 0) return;
    std::string shm_name;
    uint64_t seq = 0;
    bool ok = (type == PET_POPUP) ? t->shm.publish_popup(w, h, buf, t->scale, shm_name, seq)
                                  : t->shm.publish_frame(w, h, buf, t->scale, shm_name, seq);
    if (ok) {
        std::string esc_shm = json_escape(shm_name);
        char out[384];
        snprintf(out, sizeof(out),
                 "{\"ev\":\"frame\",\"id\":%llu,\"width\":%d,\"height\":%d,\"shm\":\"%s\",\"seq\":%llu}",
                 (unsigned long long)t->id, t->shm.view_w, t->shm.view_h, esc_shm.c_str(),
                 (unsigned long long)seq);
        emit_json(out);
    }
}

inline void CEF_CALLBACK lsh_created(cef_life_span_handler_t* self, cef_browser_t* b) {
    BrowserTab* t = tab_from(self);
    if (!t) return;
    t->browser = b;
    if (t->pending_close && b) {
        cef_browser_host_t* h = b->get_host(b);
        if (h) {
            h->close_browser(h, 1);
            h->base.release(&h->base);
        }
    }
}

inline int CEF_CALLBACK lsh_popup(cef_life_span_handler_t* self, cef_browser_t* b, cef_frame_t*, int,
                                  const cef_string_t* target_url, const cef_string_t*,
                                  cef_window_open_disposition_t, int, const cef_popup_features_t*,
                                  cef_window_info_t*, cef_client_t**, cef_browser_settings_t*,
                                  cef_dictionary_value_t**, int*) {
    BrowserTab* t = tab_from(self);
    std::string u = from_cef_str(target_url);
    if (b && t && origin_allowed(u, t->locked_origin)) {
        cef_frame_t* main = b->get_main_frame(b);
        if (main) {
            cef_string_t s = {};
            g_cef.string_utf8_to_utf16(u.data(), u.size(), &s);
            main->load_url(main, &s);
            g_cef.string_utf16_clear(&s);
            main->base.release(&main->base);
        }
    }
    return 1;
}

inline void CEF_CALLBACK lsh_before_close(cef_life_span_handler_t* self, cef_browser_t*) {
    BrowserTab* t = tab_from(self);
    if (t) {
        uint64_t id = t->id;
        t->browser = nullptr;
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
    if (g_quitting && g_tabs.empty()) {
        g_cef.quit_message_loop();
    }
}

inline void CEF_CALLBACK lh_loading(cef_load_handler_t* self, cef_browser_t*, int is_loading, int can_back, int can_fwd) {
    BrowserTab* t = tab_from(self);
    if (!t) return;
    t->loading = is_loading != 0;
    t->can_back = can_back != 0;
    t->can_forward = can_fwd != 0;
    t->emit_state();
}

inline void CEF_CALLBACK dh_address(cef_display_handler_t* self, cef_browser_t*, cef_frame_t* f, const cef_string_t* url) {
    BrowserTab* t = tab_from(self);
    if (!t || !f || !f->is_main(f)) return;
    t->url = from_cef_str(url);
    t->emit_state();
}

inline void CEF_CALLBACK dh_title(cef_display_handler_t* self, cef_browser_t*, const cef_string_t* title) {
    BrowserTab* t = tab_from(self);
    if (!t) return;
    t->title = from_cef_str(title);
    t->emit_state();
}

inline int CEF_CALLBACK rqh_before_browse(cef_request_handler_t* self, cef_browser_t*, cef_frame_t* f,
                                          cef_request_t* req, int, int) {
    if (!f || !f->is_main(f) || !req) return 0;
    BrowserTab* t = tab_from(self);
    cef_string_userfree_t u = req->get_url(req);
    std::string url = from_cef_str(u);
    if (u) g_cef.string_userfree_utf16_free(u);
    return (t && origin_allowed(url, t->locked_origin)) ? 0 : 1;
}

inline cef_render_handler_t* CEF_CALLBACK c_render(cef_client_t* s) { auto* t = tab_from(s); return t ? &t->render : nullptr; }
inline cef_life_span_handler_t* CEF_CALLBACK c_life(cef_client_t* s) { auto* t = tab_from(s); return t ? &t->life : nullptr; }
inline cef_load_handler_t* CEF_CALLBACK c_load(cef_client_t* s) { auto* t = tab_from(s); return t ? &t->load : nullptr; }
inline cef_display_handler_t* CEF_CALLBACK c_disp(cef_client_t* s) { auto* t = tab_from(s); return t ? &t->display : nullptr; }
inline cef_request_handler_t* CEF_CALLBACK c_req(cef_client_t* s) { auto* t = tab_from(s); return t ? &t->request : nullptr; }

inline void wire_tab_handlers(BrowserTab* t) {
    init_static_base(&t->client.base, sizeof(t->client));
    t->client.get_render_handler = c_render;
    t->client.get_life_span_handler = c_life;
    t->client.get_load_handler = c_load;
    t->client.get_display_handler = c_disp;
    t->client.get_request_handler = c_req;

    init_static_base(&t->render.base, sizeof(t->render));
    t->render.get_view_rect = rh_view_rect;
    t->render.get_screen_info = rh_screen_info;
    t->render.on_popup_show = rh_popup_show;
    t->render.on_popup_size = rh_popup_size;
    t->render.on_paint = rh_paint;

    init_static_base(&t->life.base, sizeof(t->life));
    t->life.on_after_created = lsh_created;
    t->life.on_before_popup = lsh_popup;
    t->life.on_before_close = lsh_before_close;

    init_static_base(&t->load.base, sizeof(t->load));
    t->load.on_loading_state_change = lh_loading;

    init_static_base(&t->display.base, sizeof(t->display));
    t->display.on_address_change = dh_address;
    t->display.on_title_change = dh_title;

    init_static_base(&t->request.base, sizeof(t->request));
    t->request.on_before_browse = rqh_before_browse;

    g_tabs[t->id] = t;
    g_by_handler[&t->client] = t;
    g_by_handler[&t->render] = t;
    g_by_handler[&t->life] = t;
    g_by_handler[&t->load] = t;
    g_by_handler[&t->display] = t;
    g_by_handler[&t->request] = t;
}
