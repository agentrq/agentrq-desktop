# Copyright 2026 Contextual, Inc. https://agentrq.com
# This notice may not be modified or removed.
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

"""Regenerate the embedded faces with FontTools + Brotli and pinned frontend node_modules."""

from pathlib import Path
from tempfile import TemporaryDirectory
from shutil import copyfile

from fontTools.merge import Merger
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

out = Path(__file__).resolve().parent
modules = out.parents[3] / "agentrq/frontend/node_modules"


def prepare(package, family, weights, slope="normal"):
    root = modules / package
    copyfile(root / "LICENSE", out / (family + "-LICENSE"))
    for weight, style in weights.items():
        with TemporaryDirectory() as temp:
            paths, characters = [], set()
            pattern = f"inter-*-wght-{slope}.woff2" if family == "Inter" else f"jetbrains-mono-*-{weight}-normal.woff2"
            for source in sorted((root / "files").glob(pattern), key=lambda p: ("-latin-" not in p.name, p.name)):
                font = TTFont(source, recalcTimestamp=False)
                characters.update(font.getBestCmap())
                if "fvar" in font:
                    instantiateVariableFont(font, {"wght": weight}, inplace=True)
                font.flavor = None
                path = Path(temp) / (source.stem + ".ttf")
                font.save(path)
                paths.append(str(path))
            # GPUI requires an m glyph in each primary face. Combine all web
            # subsets before registering a single static face per weight.
            font = Merger().merge(paths)
            font.recalcTimestamp = False
            assert characters == set(font.getBestCmap())
            name = "AgentRQ " + family
            for record in font["name"].names:
                value = {1: name, 2: style, 3: name + "-" + style, 4: name + " " + style,
                         6: name.replace(" ", "") + "-" + style, 16: name, 17: style}.get(record.nameID)
                if value:
                    record.string = value.encode(record.getEncoding())
            # Keep the entire licence in the binary as well as next to the TTF.
            font["name"].setName((root / "LICENSE").read_text(), 13, 3, 1, 0x409)
            assert font["OS/2"].usWeightClass == weight
            suffix = "" if slope == "normal" else "-" + slope
            font.save(out / f"{family}-{weight}{suffix}.ttf")


prepare("@fontsource-variable/inter", "Inter", {400: "Regular", 500: "Medium", 600: "SemiBold", 700: "Bold", 900: "Black"})
prepare("@fontsource-variable/inter", "Inter", {400: "Italic"}, "italic")
prepare("@fontsource/jetbrains-mono", "Mono", {400: "Regular", 700: "Bold"})
