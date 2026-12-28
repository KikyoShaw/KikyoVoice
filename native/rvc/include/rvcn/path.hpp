// UTF-8 paths at the engine boundary, native paths at the operating system boundary.
#pragma once
#include <climits>
#include <cstdio>
#include <filesystem>
#include <stdexcept>
#include <string>
#include <string_view>
#if defined(_WIN32)
#ifndef NOMINMAX
#define NOMINMAX
#endif
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <windows.h>
#endif

namespace rvcn {
#if defined(_WIN32)
inline std::wstring utf8_to_utf16(std::string_view text) {
  if (text.empty()) return {};
  if (text.size() > INT_MAX || text.find('\0') != std::string_view::npos)
    throw std::runtime_error("invalid UTF-8 path length or embedded NUL");
  const int length = static_cast<int>(text.size());
  const int count = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, text.data(), length, nullptr, 0);
  if (!count) throw std::runtime_error("path is not valid UTF-8");
  std::wstring wide(size_t(count), L'\0');
  if (MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, text.data(), length, wide.data(), count) != count)
    throw std::runtime_error("cannot convert UTF-8 path to UTF-16");
  return wide;
}
inline std::string utf16_to_utf8(std::wstring_view text) {
  if (text.empty()) return {};
  if (text.size() > INT_MAX) throw std::runtime_error("UTF-16 string is too long");
  const int length = static_cast<int>(text.size());
  const int count = WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, text.data(), length, nullptr, 0, nullptr, nullptr);
  if (!count) throw std::runtime_error("invalid UTF-16 string");
  std::string utf8(size_t(count), '\0');
  if (WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, text.data(), length, utf8.data(), count, nullptr, nullptr) != count)
    throw std::runtime_error("cannot convert UTF-16 to UTF-8");
  return utf8;
}
inline std::wstring module_path_utf16(HMODULE module) {
  std::wstring path(512, L'\0');
  for (;;) {
    const DWORD count = GetModuleFileNameW(module, path.data(), static_cast<DWORD>(path.size()));
    if (!count) throw std::runtime_error("cannot determine module path (Windows error " + std::to_string(GetLastError()) + ")");
    if (count < path.size()) {
      path.resize(count);
      return path;
    }
    if (path.size() >= 32768) throw std::runtime_error("module path exceeds the Windows path limit");
    path.resize(path.size() * 2);
  }
}
#endif

inline std::filesystem::path native_path(const std::string& path) {
#if defined(_WIN32)
  return std::filesystem::path(utf8_to_utf16(path));
#else
  return std::filesystem::path(path);
#endif
}
inline std::FILE* fopen_utf8(const std::string& path, const char* mode) {
#if defined(_WIN32)
  return _wfopen(utf8_to_utf16(path).c_str(), utf8_to_utf16(mode).c_str());
#else
  return std::fopen(path.c_str(), mode);
#endif
}
inline int remove_utf8(const std::string& path) {
#if defined(_WIN32)
  return _wremove(utf8_to_utf16(path).c_str());
#else
  return std::remove(path.c_str());
#endif
}
inline int rename_utf8(const std::string& from, const std::string& to) {
#if defined(_WIN32)
  return MoveFileExW(utf8_to_utf16(from).c_str(), utf8_to_utf16(to).c_str(), MOVEFILE_REPLACE_EXISTING) ? 0 : -1;
#else
  return std::rename(from.c_str(), to.c_str());
#endif
}
}  // namespace rvcn
