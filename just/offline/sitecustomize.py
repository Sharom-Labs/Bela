"""Fail-fast socket guard for the offline test process and its Python children."""

import os
import socket
import sys

EXIT_BLOCKED = 86
INET = {socket.AF_INET, socket.AF_INET6}


def blocked(operation):
    # Do not print addresses or payloads. Exit even if application code would
    # swallow a socket exception (e.g. an optional update check).
    try:
        os.write(2, f"OFFLINE GUARD: blocked network operation {operation}\n".encode())
    finally:
        try:
            if marker := os.environ.get("BELA_OFFLINE_GUARD_MARKER"):
                with open(marker, "a", encoding="ascii"):
                    pass
        finally:
            os._exit(EXIT_BLOCKED)


def audit(event, args):
    if event in DNS_EVENTS:
        blocked(event)
    if event in SOCKET_EVENTS and args[0].family in INET:
        blocked(event)


DNS_EVENTS = {
    "socket.getaddrinfo",
    "socket.getnameinfo",
    "socket.gethostbyname",
    "socket.gethostbyname_ex",
    "socket.gethostbyaddr",
    "socket.getfqdn",
}
SOCKET_EVENTS = {"socket.connect", "socket.bind", "socket.sendto", "socket.sendmsg"}
sys.addaudithook(audit)


def guard_io(method, name):
    def wrapped(sock, *args, **kwargs):
        if sock.family in INET:
            blocked(f"socket.{name}")
        return method(sock, *args, **kwargs)

    return wrapped


# Also cover inherited descriptors and Python implementations whose methods
# don't emit all of the audit events. Unix-domain IPC is not IP networking.
for name in (
    "connect",
    "connect_ex",
    "bind",
    "listen",
    "accept",
    "send",
    "sendall",
    "sendto",
    "sendmsg",
    "sendfile",
):
    if hasattr(socket.socket, name):
        setattr(socket.socket, name, guard_io(getattr(socket.socket, name), name))

os.environ["BELA_OFFLINE_GUARD_ACTIVE"] = "1"
