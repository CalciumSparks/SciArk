/*
 * SciArk native core — C ABI (contract v1).
 *
 * Link against `sciark_core` (sciark_core.dll on Windows, libsciark_core.so on Linux)
 * and ship the library next to the host executable.
 *
 *   int32_t sciark_core_invoke(const char *request_utf8, char **response_utf8_out);
 *   void    sciark_core_free(char *response_utf8);
 *   const char *sciark_core_version(void);
 *
 * `sciark_core_invoke` is thread-safe: each call opens its own SQLite connection.
 * `response_utf8_out` must be released with `sciark_core_free`, including when the
 * return value is non-zero. Passing NULL to `sciark_core_free` is a no-op.
 * `sciark_core_version` returns a static string owned by the library.
 */
#ifndef SCIARK_CORE_H
#define SCIARK_CORE_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Returned the response was written (including ok:false method errors). */
#define SCIARK_CORE_STATUS_OK 0
/* The request was not a UTF-8 JSON object with a string method. */
#define SCIARK_CORE_STATUS_DECODE_ERROR 1
/* The core panicked; the response carries internal_error. */
#define SCIARK_CORE_STATUS_PANIC 2

int32_t sciark_core_invoke(const char *request_utf8, char **response_utf8_out);
void sciark_core_free(char *response_utf8);
const char *sciark_core_version(void);

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* SCIARK_CORE_H */
