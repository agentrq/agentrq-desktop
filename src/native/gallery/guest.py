# Copyright 2026 Contextual, Inc. https://agentrq.com
# This notice may not be modified or removed.
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

"""Exercise WebKitGTK in a separate process below a native menu on GPUI/X11."""

import json
import os
import subprocess
import sys
import time
from pathlib import Path

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
gi.require_version("WebKit2", "4.1")
gi.require_version("GdkX11", "3.0")
from gi.repository import Gdk, GdkX11, GLib, Gtk, WebKit2


def wait_for(condition, description):
    deadline = time.monotonic() + 15
    while not condition():
        if time.monotonic() > deadline:
            raise TimeoutError(description)
        GLib.MainContext.default().iteration(False)
        time.sleep(0.005)


def probe(parent, directory):
    display = Gdk.Display.get_default()
    host = GdkX11.X11Window.foreign_new_for_display(display, parent)
    context = WebKit2.WebContext.new_ephemeral()
    context.set_sandbox_enabled(True)
    if not context.is_ephemeral() or not context.get_sandbox_enabled():
        raise RuntimeError("WebKit isolation unavailable")
    child = Gtk.Window()
    child.set_decorated(False)
    child.set_default_size(400, 240)
    view = WebKit2.WebView.new_with_context(context)
    view.get_settings().set_enable_javascript(False)
    child.add(view)
    child.show_all()
    child.get_window().reparent(host, 40, 40)
    view.load_html('<body style="background:#dbeafe;font:20px sans-serif;padding:20px">'
                   'Isolated browser child<br><br>WebKitGTK<br>Local document only</body>', None)
    wait_for(lambda: not view.is_loading() and view.get_estimated_load_progress() == 1,
             "WebKit document did not load")
    guest = child.get_window()
    wait_for(lambda: guest.get_root_coords(0, 0) == host.get_root_coords(40, 40),
             "WebKit child was not positioned inside GPUI")
    x, y = guest.get_root_coords(0, 0)

    def capture():
        return Gdk.pixbuf_get_from_window(Gdk.get_default_root_window(), x, y, 400, 240)

    def background(image):
        return image.get_pixels()[:3] == bytes.fromhex("dbeafe")

    wait_for(lambda: background(capture()), "WebKit did not paint")
    before = capture()
    before.savev(str(directory / "child.png"), "png", [], [])
    menu = Gtk.Menu()
    selected = []
    for label in ("Copy address", "Open in browser", "Close"):
        item = Gtk.MenuItem(label=label)
        item.connect("activate", lambda row: selected.append(row.get_label()))
        menu.append(item)
    menu.show_all()
    anchor = Gdk.Rectangle()
    anchor.x, anchor.y, anchor.width, anchor.height = 140, 80, 1, 1
    menu.popup_at_rect(guest, anchor, Gdk.Gravity.SOUTH_WEST, Gdk.Gravity.NORTH_WEST, None)
    wait_for(menu.get_mapped, "Menu did not open")
    item = menu.get_children()[0]
    box = item.get_allocation()
    mx, my = menu.get_window().get_root_coords(box.x + 12, box.y + box.height // 2)
    if not (x < mx < x + 400 and y < my < y + 240):
        raise RuntimeError("Menu outside child bounds")

    def covered():
        image = capture()
        offset = (my - y) * image.get_rowstride() + (mx - x) * image.get_n_channels()
        return image.get_pixels()[offset:offset+3] != before.get_pixels()[offset:offset+3]

    wait_for(covered, "Child obscures the menu")
    capture().savev(str(directory / "menu.png"), "png", [], [])
    with subprocess.Popen(["xdotool", "mousemove", str(mx), str(my), "sleep", "0.2", "click", "1"]):
        wait_for(lambda: selected and not menu.get_mapped(), "Menu did not receive the click")
    if selected != ["Copy address"]:
        raise RuntimeError(f"Wrong action {selected}")
    wait_for(lambda: capture().get_pixels() == before.get_pixels(), "Child did not repaint")
    result = dict(ephemeral=context.is_ephemeral(), sandbox=context.get_sandbox_enabled(),
                  javascript=view.get_settings().get_enable_javascript(), selected=selected,
                  restored=True, toolkit="WebKitGTK", platform="GPUI/X11")
    (directory / "guest.json").write_text(json.dumps(result, indent=2))
    print(result)
    child.destroy()


if __name__ == "__main__":
    if not os.environ.get("DISPLAY"):
        raise RuntimeError("Run inside an isolated X11 test display")
    with subprocess.Popen([sys.argv[1], "--window"]) as app:
        try:
            windows = subprocess.check_output(
                ["xdotool", "search", "--sync", "--onlyvisible", "--pid", str(app.pid)],
                timeout=20, text=True)
            probe(int(windows.splitlines()[-1]), Path(sys.argv[2]))
        finally:
            app.terminate()
            try:
                app.wait(timeout=5)
            except subprocess.TimeoutExpired:
                app.kill()
