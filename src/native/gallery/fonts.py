# Copyright 2026 Contextual, Inc. https://agentrq.com
# This notice may not be modified or removed.
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

"""Make fixed faces from the renderer’s Inter and optional JetBrains Mono subsets."""

import sys
from pathlib import Path

from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont


def prepare(source, output, mono=None):
    output.mkdir(exist_ok=True)
    for weight in ((400, 500, 600, 700, 900) if mono else (400, 500, 700)):
        font = TTFont(source)
        instantiateVariableFont(font, {"wght": weight}, inplace=True, updateFontNames=True)
        # A separate family per face avoids matching a system Inter installation
        # and backends that pick regular for every variable font weight.
        save(font, f"GalleryInter{weight}", output / f"{weight}.ttf")
    if mono:
        for subset in ("latin", "greek"):
            for weight in (400, 700):
                font = TTFont(mono / f"jetbrains-mono-{subset}-{weight}-normal.woff2")
                name = f"Mono{subset}{weight}"
                save(font, "Gallery" + name, output / f"{name}.ttf")


def save(font, family, path):
    for record in font["name"].names:
        if record.nameID in (1, 4, 6, 16):
            record.string = family.encode(record.getEncoding())
    font.flavor = None
    font.save(path)


if __name__ == "__main__":
    prepare(*map(Path, sys.argv[1:]))
