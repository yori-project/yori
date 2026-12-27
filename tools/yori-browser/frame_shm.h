#pragma once
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include <string>
#include <vector>

// Double-buffered POSIX shared memory for BGRA8888 frames, with PET_POPUP compositing.
// macOS requires shm_open names <= 31 bytes (PSHMNAMLEN), so names stay short: /yb-<pid>-<id>-<slot>.
struct FrameShm {
    uint64_t browser_id = 0;
    void* map[2] = { nullptr, nullptr };
    size_t cap[2] = { 0, 0 };
    std::string name[2];
    int slot = 0;
    uint64_t seq = 0;

    // Last popup widget overlay (e.g. <select> dropdown) in physical pixels.
    bool popup_show = false;
    int popup_x = 0;
    int popup_y = 0;
    int popup_w = 0;
    int popup_h = 0;
    std::vector<uint8_t> popup_pixels;

    // Cached main view frame so popup-only repaints can recomposite immediately.
    int view_w = 0;
    int view_h = 0;
    std::vector<uint8_t> view_pixels;

    ~FrameShm() { cleanup(); }

    void cleanup() {
        for (int i = 0; i < 2; ++i) {
            if (map[i]) {
                munmap(map[i], cap[i]);
                map[i] = nullptr;
                cap[i] = 0;
            }
            if (!name[i].empty()) {
                shm_unlink(name[i].c_str());
                name[i].clear();
            }
        }
    }

    bool ensure_slot(int s, size_t need) {
        if (map[s] && cap[s] >= need) return true;
        if (map[s]) {
            munmap(map[s], cap[s]);
            map[s] = nullptr;
            cap[s] = 0;
        }
        if (!name[s].empty()) {
            shm_unlink(name[s].c_str());
            name[s].clear();
        }
        size_t alloc = need < (4 * 1024 * 1024) ? (4 * 1024 * 1024) : need;
        char buf[32];
        snprintf(buf, sizeof(buf), "/yb-%u-%u-%d", (unsigned)(getpid() & 0xFFFF),
                 (unsigned)(browser_id & 0xFF), s);
        shm_unlink(buf);
        int fd = shm_open(buf, O_CREAT | O_RDWR, 0600);
        if (fd < 0) return false;
        if (ftruncate(fd, (off_t)alloc) != 0) {
            close(fd);
            shm_unlink(buf);
            return false;
        }
        void* p = mmap(nullptr, alloc, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
        close(fd);
        if (p == MAP_FAILED) {
            shm_unlink(buf);
            return false;
        }
        map[s] = p;
        cap[s] = alloc;
        name[s] = buf;
        return true;
    }

    bool publish_frame(int w, int h, const void* bgra, float scale, std::string& out_shm, uint64_t& out_seq) {
        size_t bytes = (size_t)w * (size_t)h * 4;
        if (bytes == 0 || !bgra) return false;
        view_w = w;
        view_h = h;
        view_pixels.resize(bytes);
        memcpy(view_pixels.data(), bgra, bytes);
        return write_composited(scale, out_shm, out_seq);
    }

    bool publish_popup(int w, int h, const void* bgra, float scale, std::string& out_shm, uint64_t& out_seq) {
        size_t bytes = (size_t)w * (size_t)h * 4;
        if (bytes == 0 || !bgra) return false;
        popup_w = w;
        popup_h = h;
        popup_pixels.resize(bytes);
        memcpy(popup_pixels.data(), bgra, bytes);
        return write_composited(scale, out_shm, out_seq);
    }

    bool write_composited(float scale, std::string& out_shm, uint64_t& out_seq) {
        if (view_w <= 0 || view_h <= 0 || view_pixels.empty()) return false;
        size_t bytes = (size_t)view_w * (size_t)view_h * 4;
        int s = slot;
        slot = 1 - slot;
        if (!ensure_slot(s, bytes)) return false;
        uint8_t* dst = (uint8_t*)map[s];
        memcpy(dst, view_pixels.data(), bytes);
        if (popup_show && popup_w > 0 && popup_h > 0 && !popup_pixels.empty()) {
            int ox = (int)(popup_x * scale);
            int oy = (int)(popup_y * scale);
            for (int py = 0; py < popup_h; ++py) {
                int dy = oy + py;
                if (dy < 0 || dy >= view_h) continue;
                int x0 = ox < 0 ? 0 : ox;
                int sx0 = x0 - ox;
                int copy_w = popup_w - sx0;
                if (x0 + copy_w > view_w) copy_w = view_w - x0;
                if (copy_w <= 0) continue;
                memcpy(dst + ((size_t)dy * (size_t)view_w + (size_t)x0) * 4,
                       popup_pixels.data() + ((size_t)py * (size_t)popup_w + (size_t)sx0) * 4,
                       (size_t)copy_w * 4);
            }
        }
        out_shm = name[s];
        out_seq = ++seq;
        return true;
    }
};
