#pragma once
#include <stdint.h>

enum {
    VIA_INVALID = 0, VIA_CHECK_EXTERNAL = 1, VIA_ASK_ENABLE = 2,
    VIA_SELECT_NODE = 3, VIA_REQUIRE_CORE = 4
};
uint32_t via_ports_valid(uint32_t http, uint32_t socks);
uint32_t via_launch_step(uint32_t enabled, uint32_t built_in, uint32_t selected);
uint32_t via_link_valid(const char *link);
uint32_t via_launch_valid(const char *host, uint32_t port, const char *bypass, const char *path, uint32_t mode);
