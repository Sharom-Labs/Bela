"""End a pytest-xdist worker whose controller has gone.

A worker normally exits when its controller closes the channel, but one busy
in a test never reads it. Such an orphan holds no CPU slot (its unit's pool
went with the controller) yet can keep a core busy for days. A daemon thread notices the
reparenting and exits the process.
"""

import os
import threading

POLL_SECONDS = 5.0
EXIT_CODE = 75  # EX_TEMPFAIL


def orphaned(parent: int) -> bool:
    """Whether this process's parent is no longer `parent`."""
    return os.getppid() != parent


def start(parent: int | None = None, poll: float = POLL_SECONDS, exit=os._exit):
    """Watch for the parent's exit (POSIX reparents the orphan); returns the
    thread. Windows never changes a process's recorded parent: a no-op there."""
    if os.name == "nt":
        return None
    parent = os.getppid() if parent is None else parent
    stop = threading.Event()

    def watch():
        while not stop.wait(poll):
            if orphaned(parent):
                exit(EXIT_CODE)
                return

    thread = threading.Thread(target=watch, name="orphan-watch", daemon=True)
    thread.stop = stop
    thread.start()
    return thread
