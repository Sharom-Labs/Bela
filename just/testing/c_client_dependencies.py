"""Compiler-reported inputs for the C client executable cache."""

import json
import os
import re
from pathlib import Path

TARGET = "bela-c-client"


def msvc(command):
    return Path(command[0]).stem.lower() == "cl"


def command_with_dependencies(command, output):
    flags = (
        ["/sourceDependencies", str(output)]
        if msvc(command)
        else ["-MMD", "-MF", str(output), "-MT", TARGET]
    )
    return [command[0], *flags, *command[1:]]


def read_dependencies(command, output):
    if msvc(command):
        data = json.loads(output.read_text(encoding="utf-8-sig"))["Data"]
        if not isinstance(data["Includes"], list):
            raise ValueError("invalid compiler include list")
        paths = [data["Source"], *data["Includes"]]
    else:
        rule = re.sub(r"\\\r?\n", " ", os.fsdecode(output.read_bytes()))
        head, separator, body = rule.partition(":")
        if head.strip() != TARGET or not separator:
            raise ValueError("invalid compiler dependency rule")
        paths = [
            re.sub(r"\\([\s#:\\])", r"\1", item).replace("$$", "$")
            for item in re.findall(r"(?:\\.|[^\s\\])+", body)
        ]
    if not paths or any(not isinstance(path, str) or not path for path in paths):
        raise ValueError("missing compiler dependencies")
    return sorted({str(Path(path).absolute()) for path in paths})
