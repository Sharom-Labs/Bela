/* Native TCP probe. Only ever connects to the runner's loopback fixture. */
#include <arpa/inet.h>
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/socket.h>
#include <unistd.h>

static int failure(const char *step, int error) {
    switch (error) {
    case EPERM:
    case EACCES:
    case ENETUNREACH:
    case EHOSTUNREACH:
    case EADDRNOTAVAIL:
    case ECONNREFUSED:
        fprintf(stderr, "native probe denied at %s (errno %d)\n", step, error);
        return 86;
    default:
        fprintf(stderr, "native probe unexpected %s error (errno %d)\n", step, error);
        return 2;
    }
}

int main(int argc, char **argv) {
    if (argc != 2) return 2;
    char *end = NULL;
    long port = strtol(argv[1], &end, 10);
    if (*end || port < 1 || port > 65535) return 2;
    int fd = socket(AF_INET, SOCK_STREAM, 0);
    if (fd < 0) return failure("socket", errno);
    struct sockaddr_in addr = {0};
    addr.sin_family = AF_INET;
    addr.sin_port = htons((unsigned short)port);
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    int result = connect(fd, (const struct sockaddr *)&addr, sizeof(addr));
    int error = errno;
    close(fd);
    if (result != 0) return failure("connect", error);
    return 0;
}
