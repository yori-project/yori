#pragma once
#include <ctype.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <string>

// Minimal strict JSON helpers for line-framed stdin/stdout IPC.
inline std::string json_escape(const char* s, size_t len) {
    std::string out;
    out.reserve(len + 8);
    for (size_t i = 0; i < len; ++i) {
        unsigned char c = (unsigned char)s[i];
        if (c == '"') out += "\\\"";
        else if (c == '\\') out += "\\\\";
        else if (c == '\n') out += "\\n";
        else if (c == '\r') out += "\\r";
        else if (c == '\t') out += "\\t";
        else if (c < 0x20) {
            char buf[8];
            snprintf(buf, sizeof(buf), "\\u%04x", c);
            out += buf;
        } else {
            out.push_back((char)c);
        }
    }
    return out;
}

inline std::string json_escape(const std::string& s) {
    return json_escape(s.data(), s.size());
}

inline const char* json_find_key(const std::string& line, const char* key) {
    std::string needle = "\"";
    needle += key;
    needle += "\"";
    size_t pos = 0;
    while ((pos = line.find(needle, pos)) != std::string::npos) {
        size_t p = pos + needle.size();
        while (p < line.size() && isspace((unsigned char)line[p])) ++p;
        if (p < line.size() && line[p] == ':') {
            ++p;
            while (p < line.size() && isspace((unsigned char)line[p])) ++p;
            return line.c_str() + p;
        }
        pos += needle.size();
    }
    return nullptr;
}

inline bool json_get_string(const std::string& line, const char* key, std::string& out) {
    const char* p = json_find_key(line, key);
    if (!p || *p != '"') return false;
    ++p;
    out.clear();
    while (*p && *p != '"') {
        if (*p == '\\' && p[1]) {
            ++p;
            if (*p == 'n') out.push_back('\n');
            else if (*p == 'r') out.push_back('\r');
            else if (*p == 't') out.push_back('\t');
            else if (*p == 'u' && p[1] && p[2] && p[3] && p[4]) {
                char hex[5] = { p[1], p[2], p[3], p[4], 0 };
                unsigned cp = (unsigned)strtoul(hex, nullptr, 16);
                if (cp < 0x80) out.push_back((char)cp);
                else if (cp < 0x800) {
                    out.push_back((char)(0xC0 | (cp >> 6)));
                    out.push_back((char)(0x80 | (cp & 0x3F)));
                } else {
                    out.push_back((char)(0xE0 | (cp >> 12)));
                    out.push_back((char)(0x80 | ((cp >> 6) & 0x3F)));
                    out.push_back((char)(0x80 | (cp & 0x3F)));
                }
                p += 4;
            } else {
                out.push_back(*p);
            }
        } else {
            out.push_back(*p);
        }
        ++p;
    }
    return *p == '"';
}

inline int64_t json_get_i64(const std::string& line, const char* key, int64_t def = 0) {
    const char* p = json_find_key(line, key);
    if (!p) return def;
    char* end = nullptr;
    long long v = strtoll(p, &end, 10);
    return end != p ? (int64_t)v : def;
}

inline double json_get_f64(const std::string& line, const char* key, double def = 0.0) {
    const char* p = json_find_key(line, key);
    if (!p) return def;
    char* end = nullptr;
    double v = strtod(p, &end);
    return end != p ? v : def;
}

inline bool json_get_bool(const std::string& line, const char* key, bool def = false) {
    const char* p = json_find_key(line, key);
    if (!p) return def;
    if (strncmp(p, "true", 4) == 0) return true;
    if (strncmp(p, "false", 5) == 0) return false;
    return def;
}
