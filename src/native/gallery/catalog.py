# Copyright 2026 Contextual, Inc. https://agentrq.com
# This notice may not be modified or removed.
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

"""Build a local, offline gallery from an extracted Pano register and a capture run."""

import csv
import hashlib
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
RETIRED = {"C004", "C008", "C138", "TP001", "TP002", "V035"}


def read_table(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.DictReader(stream, delimiter="\t" if path.suffix == ".tsv" else ","))


def by_id(rows):
    index = {row["id"]: row for row in rows}
    if len(index) != len(rows) or not all(re.fullmatch("[A-Z]+[0-9]{3}", i) for i in index):
        raise ValueError("Duplicate or malformed fixture ID")
    return index


def providers(row):
    # A2uiNode's component dispatch excludes the node, pinned card and surface.
    if row["id"] == "DY018":
        return [f"A{i:03}" for i in range(1, 24) if i not in (14, 15, 19)]
    if row["id"].startswith("DY"):
        return re.findall(r"\b[A-Z]+[0-9]{3}\b", row["cases"])
    return []


def pinned_link(row, pins):
    repo, path = row["source"].split("/", 1)
    sha = {"agentrq": pins["core"], "agentrq-pro": pins["pro"]}.get(repo)
    if not sha:
        repo, path, sha = "agentrq-desktop", "src/" + row["source"], pins["desktop"]
    path, *position = path.split(":")
    return f"https://github.com/agentrq/{repo}/blob/{sha}/{path}" + (
        "#L" + position[0] if position else "")


def catalog(directory, pins):
    checks = by_id(read_table(directory / "checks.csv"))
    retired = by_id(read_table(directory / "retired.csv"))
    if set(retired) != RETIRED or RETIRED.intersection(checks):
        raise ValueError("Retired IDs must remain in history only")
    baseline = by_id(read_table(HERE.parent / "fixtures.tsv"))
    for key, row in checks.items():
        row.update(owners=row["owner"].split(), consumers=row["screens"].split(","),
                   providers=providers(row), children=[], usedBy=[], supplies=[],
                   elements=[], props=[], routes=[], pinnedRoutes=[], observations=[])
        # A reproducible starting case even for unimplemented renderers. Keep
        # the case description separate from observed and approved states.
        row["input"] = {"id": key, "content": row["fixture"], "part": row["part"],
                        "viewport": [1024, 800], "clock": "2026-10-14T12:00:00Z",
                        "pointer": [0, 0], "focus": None, "theme": "light", "scale": 1}
        if key in baseline:
            row["pin"] = {**baseline[key], "url": pinned_link(baseline[key], pins)}
    for key, row in checks.items():
        for field, inverse in (("owners", "children"), ("consumers", "usedBy"),
                               ("providers", "supplies")):
            for target in row[field]:
                if target != key:
                    checks[target][inverse].append(key)
    for table in ("elements", "props"):
        for item in read_table(directory / (table + ".csv")):
            owner = checks[item["owner"]]
            if item["fixture"] != owner["fixture"]:
                raise ValueError(f"Wrong owner for {item['fixture']}")
            owner[table].append(item)
    for key, row in checks.items():
        if key.startswith(("SL", "DY")):
            row["site"], = [e for e in checks[row["owner"]]["elements"]
                            if (e["line"], e["column"]) == (row["line"], row["column"])]
    for root, field in ((directory, "routes"), (HERE.parent, "pinnedRoutes")):
        for route in read_table(root / "routes.tsv"):
            for key in set(re.findall(r"\bA?V[0-9]{3}\b", route["outlets"] + " " + route["off"])):
                if key not in retired:
                    checks[key][field].append(route)
    for table in ("boolean", "isolated"):
        for item in read_table(HERE.parent / (table + ".tsv")):
            if item["id"] in checks:
                checks[item["id"]]["observations"].append(item)
    return {"checks": checks, "retired": retired}


def verify(directory):
    results = json.loads((directory / "results.json").read_text())
    pins = results["pins"]
    if not re.fullmatch("[0-9a-f]{40}", pins["desktop"]):
        raise ValueError("Invalid desktop revision")
    for name, key in (("agentrq", "core"), ("agentrq-pro", "pro")):
        pin = subprocess.check_output(["git", "rev-parse", "HEAD:src/" + name],
                                      cwd=HERE, text=True).strip()
        captured = subprocess.check_output(["git", "rev-parse", pins["desktop"] + ":src/" + name],
                                           cwd=HERE, text=True).strip()
        if pins[key] != pin or captured != pin:
            raise ValueError("Capture does not match desktop " + name)
    for case in results["cases"]:
        if len(case["paths"]) != 3 or len(case["hashes"]) != 3:
            raise ValueError("Incomplete pair")
        for name, digest in zip(case["paths"], case["hashes"]):
            if not re.fullmatch(r"[\w.-]+\.png", name):
                raise ValueError("Invalid image name")
            if hashlib.sha256((directory / name).read_bytes()).hexdigest() != digest:
                raise ValueError("Stale image " + name)
    return results


def build(registers, directory):
    results = verify(directory)
    data = catalog(registers, results["pins"])
    for case in results["cases"]:
        for key in case["ids"]:
            if "pin" not in data["checks"][key]:
                raise ValueError("No pinned fixture " + key)
    for case in results.get("providerCases", []):
        for key, providers in case["resolved"].items():
            owner = data["checks"][key]
            for provider in providers:
                target = provider["id"]
                if target not in owner["providers"] or "pin" not in data["checks"][target]:
                    raise ValueError(f"Unexpected pinned provider {target} at {key}")
    data["run"] = results
    (directory / "catalog.js").write_text("const gallery = " + json.dumps(data), encoding="utf-8")
    for name in ("index.html", "viewer.js"):
        shutil.copyfile(HERE / name, directory / name)


if __name__ == "__main__":
    build(*map(Path, sys.argv[1:]))
