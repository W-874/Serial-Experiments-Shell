// SPDX-License-Identifier: GPL-3.0-or-later
// Linux-PAM owns successful responses. On error, wipe every local allocation.
// Only the disposable worker calls these functions. No GUI or session socket.
#define _GNU_SOURCE
#include <errno.h>
#include <pwd.h>
#include <signal.h>
#include <stdint.h>
#include <security/pam_appl.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/resource.h>
#include <unistd.h>

static int transfer(int fd, void *ptr, size_t size) {
    char *p = ptr;
    while (size) {
        ssize_t n = fd == 0 ? read(fd, p, size) : write(fd, p, size);
        if (n < 0 && errno == EINTR) continue;
        if (n <= 0) return -1;
        p += n;
        size -= n;
    }
    return 0;
}

static int converse(int count, const struct pam_message **messages,
                    struct pam_response **result, void *unused) {
    (void)unused;
    if (count < 1 || count > PAM_MAX_NUM_MSG || !messages || !result)
        return PAM_CONV_ERR;
    struct pam_response *replies = calloc(count, sizeof(*replies));
    if (!replies) return PAM_BUF_ERR;
    for (int i = 0; i < count; i++) {
        if (!messages[i]) goto reject;
        int kind = messages[i]->msg_style;
        if (kind != PAM_PROMPT_ECHO_OFF && kind != PAM_PROMPT_ECHO_ON &&
            kind != PAM_ERROR_MSG && kind != PAM_TEXT_INFO) goto reject;
        const char *text = messages[i]->msg ? messages[i]->msg : "";
        uint16_t len = strnlen(text, 1024);
        uint8_t header[] = {kind, len & 255, len >> 8};
        if (transfer(1, header, sizeof(header)) || transfer(1, (void *)text, len)) goto reject;
        if (kind == PAM_TEXT_INFO || kind == PAM_ERROR_MSG) continue;
        uint8_t length[2];
        if (transfer(0, length, 2)) goto reject;
        size_t size = length[0] + 256u * length[1];
        if (size > 480) goto reject;
        replies[i].resp = calloc(481, 1);
        if (!replies[i].resp || transfer(0, replies[i].resp, size) ||
            memchr(replies[i].resp, 0, size)) goto reject;
    }
    *result = replies;
    return PAM_SUCCESS;
reject:
    for (int i = 0; i < count; i++) {
        if (replies[i].resp) explicit_bzero(replies[i].resp, 481);
        free(replies[i].resp);
    }
    free(replies);
    return PAM_CONV_ERR;
}

int ses_pam_worker(void) {
    struct rlimit zero = {0,0};
    if (getuid() == 0 || getuid() != geteuid() ||
        setrlimit(RLIMIT_CORE, &zero) || prctl(PR_SET_DUMPABLE, 0)) return 2;
    if (prctl(PR_SET_PDEATHSIG, SIGKILL) || getppid() == 1) return 2;
    // Do not silently inherit an unconfigured system's PAM "other" stack.
    if (access("/etc/pam.d/ses-lock", F_OK) &&
        access("/usr/lib/pam.d/ses-lock", F_OK)) return 2;
    struct passwd entry, *found = NULL;
    char buf[65536];
    if (getpwuid_r(getuid(), &entry, buf, sizeof(buf), &found) ||
        !found || !entry.pw_name || !*entry.pw_name) return 2;
    pam_handle_t *handle = NULL;
    struct pam_conv conv = {converse, NULL};
    int rc = pam_start("ses-lock", entry.pw_name, &conv, &handle);
    if (rc != PAM_SUCCESS) return 2;
    rc = pam_authenticate(handle, PAM_DISALLOW_NULL_AUTHTOK);
    if (rc == PAM_SUCCESS) rc = pam_acct_mgmt(handle, 0);
    const void *user = NULL;
    if (rc == PAM_SUCCESS && (pam_get_item(handle, PAM_USER, &user) != PAM_SUCCESS ||
        !user || strcmp(user, entry.pw_name))) rc = PAM_AUTH_ERR;
    int ended = pam_end(handle, rc);
    if (ended != PAM_SUCCESS || rc != PAM_SUCCESS) return 1;
    uint8_t accepted[] = {0,0,0};
    return transfer(1, accepted, sizeof(accepted)) == 0 ? 0 : 2;
}
