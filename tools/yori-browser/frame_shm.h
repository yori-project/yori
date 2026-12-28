#pragma once
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <string>
#include <vector>

#if defined(_WIN32)
#include <windows.h>
#include <bcrypt.h>
#include <sddl.h>
#pragma comment(lib, "bcrypt.lib")
#pragma comment(lib, "advapi32.lib")
#else
#include <fcntl.h>
#include <sys/mman.h>
#include <unistd.h>
#endif

// Double-buffered shared memory for BGRA8888 frames, with PET_POPUP compositing.
// Unix uses POSIX shm_open (names <= 31 bytes for macOS PSHMNAMLEN).
// Windows uses named sections `Local\yori-browser-<128 random bits>-<slot>`
// with a user-only DACL, refusing existing names.
struct FrameShm {
    uint64_t browser_id = 0;
    void* map[2] = { nullptr, nullptr };
    size_t cap[2] = { 0, 0 };
    std::string name[2];
#if defined(_WIN32)
    HANDLE mapping[2] = { nullptr, nullptr };
#endif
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
#if defined(_WIN32)
            if (map[i]) {
                UnmapViewOfFile(map[i]);
                map[i] = nullptr;
                cap[i] = 0;
            }
            if (mapping[i]) {
                CloseHandle(mapping[i]);
                mapping[i] = nullptr;
            }
            name[i].clear();
#else
            if (map[i]) {
                munmap(map[i], cap[i]);
                map[i] = nullptr;
                cap[i] = 0;
            }
            if (!name[i].empty()) {
                shm_unlink(name[i].c_str());
                name[i].clear();
            }
#endif
        }
    }

    bool ensure_slot(int s, size_t need) {
        if (map[s] && cap[s] >= need) return true;
#if defined(_WIN32)
        if (map[s]) {
            UnmapViewOfFile(map[s]);
            map[s] = nullptr;
            cap[s] = 0;
        }
        if (mapping[s]) {
            CloseHandle(mapping[s]);
            mapping[s] = nullptr;
        }
        name[s].clear();
        size_t alloc = need < (4 * 1024 * 1024) ? (4 * 1024 * 1024) : need;
        uint8_t rnd[16] = {};
        if (BCryptGenRandom(nullptr, rnd, sizeof(rnd), BCRYPT_USE_SYSTEM_PREFERRED_RNG) != 0) {
            return false;
        }
        char hex[33];
        for (int i = 0; i < 16; ++i) snprintf(hex + i * 2, 3, "%02x", rnd[i]);
        char buf[96];
        snprintf(buf, sizeof(buf), "Local\\yori-browser-%s-%d", hex, s);

        PSECURITY_DESCRIPTOR sd = nullptr;
        // Grant full access strictly to the object owner (current Windows user).
        if (!ConvertStringSecurityDescriptorToSecurityDescriptorA(
                "D:P(A;;GA;;;OW)", SDDL_REVISION_1, &sd, nullptr)) {
            return false;
        }
        SECURITY_ATTRIBUTES sa = {};
        sa.nLength = sizeof(sa);
        sa.lpSecurityDescriptor = sd;
        sa.bInheritHandle = FALSE;

        DWORD hi = (DWORD)((uint64_t)alloc >> 32);
        DWORD lo = (DWORD)(alloc & 0xFFFFFFFFu);
        HANDLE h = CreateFileMappingA(INVALID_HANDLE_VALUE, &sa, PAGE_READWRITE, hi, lo, buf);
        DWORD err = GetLastError();
        LocalFree(sd);
        if (!h || err == ERROR_ALREADY_EXISTS) {
            if (h) CloseHandle(h);
            return false;
        }
        void* p = MapViewOfFile(h, FILE_MAP_ALL_ACCESS, 0, 0, alloc);
        if (!p) {
            CloseHandle(h);
            return false;
        }
        mapping[s] = h;
        map[s] = p;
        cap[s] = alloc;
        name[s] = buf;
        return true;
#else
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
        unsigned char rnd[8] = {};
#if defined(__APPLE__)
        arc4random_buf(rnd, sizeof(rnd));
#else
        int ufd = open("/dev/urandom", O_RDONLY);
        if (ufd < 0 || read(ufd, rnd, sizeof(rnd)) != (ssize_t)sizeof(rnd)) {
            if (ufd >= 0) close(ufd);
            return false;
        }
        close(ufd);
#endif
        char hex[17];
        for (int i = 0; i < 8; ++i) snprintf(hex + i * 2, 3, "%02x", rnd[i]);
        char buf[32];
        snprintf(buf, sizeof(buf), "/yb-%s-%d", hex, s);
        int fd = shm_open(buf, O_CREAT | O_EXCL | O_RDWR, 0600);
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
#endif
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
