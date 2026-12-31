# Copyright 2026 Contextual, Inc. https://agentrq.com
# This notice may not be modified or removed.
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

"""Make fixed faces from the same Inter variable font the renderer imports."""

import sys
from pathlib import Path

from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont


def prepare(source, output):
    output.mkdir(exist_ok=True)
    for weight in (400, 500, 700):
        font = TTFont(source)
        instantiateVariableFont(font, {"wght": weight}, inplace=True, updateFontNames=True)
        # A separate family per face avoids matching a system Inter installation
        # and backends that pick regular for every variable font weight.
        family = f"GalleryInter{weight}"
        for record in font["name"].names:
            if record.nameID in (1, 4, 6, 16):
                record.string = family.encode(record.getEncoding())
        font.flavor = None
        font.save(output / f"{weight}.ttf")


if __name__ == "__main__":
    prepare(*map(Path, sys.argv[1:]))
