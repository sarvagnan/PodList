#!/usr/bin/env python3
"""Read PodList GPUI's accessibility tree over AT-SPI and drive it with X11 input.

Run by `a11y/linux-atspi.sh` inside a disposable Linux session (Xvfb, a private
D-Bus session bus and the AT-SPI registry). It reports what the platform
accessibility layer exposes and which node it says has focus after real
keystrokes. This is the AT-SPI layer Orca reads; it does not run Orca or check
speech.

Usage: atspi_probe.py <report.json>
Set PODLIST_A11Y_IME=1 (with ibus-daemon and ibus-mozc running) to also check
XKB dead keys and a Japanese composition.
"""

import json
import os
import subprocess
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi  # noqa: E402

REPORT = sys.argv[1] if len(sys.argv) > 1 else "atspi-report.json"
results = {"checks": [], "focus": [], "trees": {}}


def check(name, ok, detail=""):
    results["checks"].append({"name": name, "ok": bool(ok), "detail": detail})
    print(("PASS " if ok else "FAIL ") + name + (f": {detail}" if detail else ""), flush=True)


def role_of(acc):
    """Newer AT-SPI releases call a push button just "button"."""
    role = acc.get_role_name()
    return "push button" if role == "button" else role


def describe(acc):
    try:
        states = acc.get_state_set()
        flags = [
            s
            for s in ("focused", "focusable", "selected", "checked", "expanded", "editable", "enabled")
            if states.contains(getattr(Atspi.StateType, s.upper()))
        ]
        actions = []
        try:
            act = acc.get_action_iface()
            if act:
                actions = [act.get_action_name(i) for i in range(act.get_n_actions())]
        except Exception:
            pass
        text = caret = None
        try:
            if "Text" in acc.get_interfaces():
                text = Atspi.Text.get_text(acc, 0, -1)
                caret = Atspi.Text.get_caret_offset(acc)
        except Exception:
            pass
        return {
            "role": role_of(acc),
            "name": acc.get_name() or "",
            "description": acc.get_description() or "",
            "states": flags,
            "actions": actions,
            "text": text,
            "caret": caret,
        }
    except Exception as e:  # nodes can vanish between frames
        return {"role": "?", "name": "", "error": str(e)}


def walk(acc, depth=0, out=None, limit=4000):
    out = [] if out is None else out
    if acc is None or len(out) >= limit:
        return out
    d = describe(acc)
    d["depth"] = depth
    out.append(d)
    try:
        for i in range(acc.get_child_count()):
            walk(acc.get_child_at_index(i), depth + 1, out, limit)
    except Exception:
        pass
    return out


def find_app(timeout=60):
    end = time.time() + timeout
    while time.time() < end:
        desktop = Atspi.get_desktop(0)
        for i in range(desktop.get_child_count()):
            app = desktop.get_child_at_index(i)
            if app is None:
                continue
            tree = walk(app, limit=50)
            if any(n["name"] == "PodList" and n["role"] == "application" for n in tree) or "podlist" in (
                app.get_name() or ""
            ).lower():
                return app
        time.sleep(1)
    return None


def focused(app):
    for n in walk(app):
        if "focused" in n["states"]:
            # The deepest focused node is the one Orca announces.
            last = n
    return locals().get("last")


def key(*keys):
    subprocess.run(["xdotool", "key", "--clearmodifiers", *keys], check=False)
    time.sleep(0.6)


def type_text(text):
    subprocess.run(["xdotool", "type", "--delay", "60", text], check=False)
    time.sleep(0.6)


def find(app, role, name=None):
    for n in walk(app):
        if n["role"] == role and (name is None or n["name"] == name):
            return n
    return None


def find_acc(acc, role, name):
    """The live accessible, for actions."""
    if acc is None:
        return None
    try:
        if role_of(acc) == role and (acc.get_name() or "") == name:
            return acc
        for i in range(acc.get_child_count()):
            hit = find_acc(acc.get_child_at_index(i), role, name)
            if hit is not None:
                return hit
    except Exception:
        return None
    return None


def main():
    app = find_app()
    check("app is registered on the AT-SPI bus", app is not None)
    if app is None:
        json.dump(results, open(REPORT, "w"), indent=1, ensure_ascii=False)
        return 1
    results["trees"]["onboarding"] = walk(app)
    # A fresh profile asks where the Library lives. Answer through AT-SPI's
    # action interface, as a screen reader's activate command does.
    local = find_acc(app, "push button", "Use this computer")
    act = local.get_action_iface() if local is not None else None
    activated = bool(act and act.do_action(0))
    check("AT-SPI click on Use this computer", activated)
    if activated:
        for _ in range(20):
            time.sleep(0.5)
            if find(app, "list box") or find(app, "link", "Settings"):
                break
    tree = walk(app)
    results["trees"]["initial"] = tree
    roles = {n["role"] for n in tree}
    check("tree has a frame and the application node", {"frame", "application"} <= roles, sorted(roles))
    unnamed = [
        n
        for n in tree
        if n["role"] in ("push button", "link", "radio button", "check box", "entry", "slider", "list item", "heading", "page tab")
        and not n["name"].strip()
    ]
    check("every control and heading has a name", not unnamed, json.dumps(unnamed[:5], ensure_ascii=False))

    # Keyboard: Tab moves focus between named, focusable nodes.
    heard = []
    for _ in range(12):
        key("Tab")
        f = focused(app)
        heard.append(f and f"{f['role']}: {f['name']}")
    results["focus"].append({"walk": heard})
    check(
        "Tab walk reports a named focused node each time",
        all(h and not h.startswith(("frame", "application", "embedded")) and not h.endswith(": ") for h in heard),
        json.dumps(heard, ensure_ascii=False),
    )

    # A dialog opened from the keyboard: Ctrl+N asks for a Playlist name.
    key("Escape")
    key("ctrl+n")
    tree = walk(app)
    results["trees"]["new-playlist"] = tree
    dialog = find(app, "dialog")
    check("Ctrl+N opens a dialog in the tree", dialog is not None, dialog and dialog["name"])
    f = focused(app)
    check(
        "the Playlist name field is the focused node",
        f is not None and f["role"] == "entry",
        json.dumps(f, ensure_ascii=False),
    )
    type_text("Morning a11y")
    f = focused(app)
    # AT-SPI has a Text interface only when the field holds an AccessKit text run.
    results["focus"].append({"after typing": f})
    check(
        "the typed text is readable through the entry's Text interface",
        f is not None and f["role"] == "entry" and f.get("text") == "Morning a11y",
        json.dumps(f, ensure_ascii=False),
    )
    key("Escape")
    check("Escape closes the dialog", find(app, "dialog") is None)

    # An AT-SPI action, as Orca's activate would send it.
    settings = find_acc(app, "link", "Settings")
    if settings is None:
        check("Settings link is present", False)
    else:
        act = settings.get_action_iface()
        names = [act.get_action_name(i) for i in range(act.get_n_actions())] if act else []
        idx = names.index("click") if "click" in names else 0
        ok = bool(act and act.do_action(idx))
        time.sleep(1.0)
        dialog = find(app, "dialog")
        check(
            "AT-SPI click on the Settings link opens Settings",
            ok and dialog is not None and dialog["name"] == "Settings",
            f"actions={names} dialog={dialog and dialog['name']}",
        )
        results["trees"]["settings"] = walk(app)
        key("Escape")

    if os.environ.get("PODLIST_A11Y_IME"):
        input_methods(app)

    json.dump(results, open(REPORT, "w"), indent=1, ensure_ascii=False)
    return 0 if all(c["ok"] for c in results["checks"]) else 1


def entry_text(app):
    f = focused(app)
    return f and f["role"] == "entry" and f.get("text")


def input_methods(app):
    """XKB dead keys and an IBus Mozc composition, read back over AT-SPI."""
    key("ctrl+n")
    subprocess.run(["setxkbmap", "-layout", "us", "-variant", "intl"], check=False)
    time.sleep(0.5)
    key("dead_acute")
    key("e")
    key("dead_grave")
    key("a")
    text = entry_text(app)
    subprocess.run(["setxkbmap", "-layout", "us"], check=False)
    check("XKB dead keys compose é and à", text == "éà", repr(text))
    key("ctrl+a")
    key("BackSpace")

    engine = subprocess.run(["ibus", "engine", "mozc-jp"], capture_output=True, text=True)
    time.sleep(1)
    current = subprocess.run(["ibus", "engine"], capture_output=True, text=True).stdout.strip()
    if current != "mozc-jp":
        check("IBus Mozc engine is active", False, engine.stderr.strip())
        return
    key("Hiragana")
    for k in "toukyou":
        key(k)
    composing = entry_text(app)
    check("Mozc shows the composition in the field", composing == "とうきょう", repr(composing))
    key("space")
    time.sleep(1)
    key("Return")
    committed = entry_text(app)
    check(
        "Return commits the conversion without submitting",
        committed == "東京" and find(app, "dialog") is not None,
        repr(committed),
    )
    key("Escape")


if __name__ == "__main__":
    sys.exit(main())
