#!/usr/bin/env python3
"""Drive the web build in headless Chrome over the DevTools pipe.

Loads the page, presses keys and saves a screenshot after each step. Prints
the page's console messages and exceptions so a failure is visible.

Build and serve the bundle first:

    tools/build_web.sh
    python3 -m http.server 8765 --bind 127.0.0.1 --directory web-dist

usage: tools/web_smoke.py [--mobile] [--size WxH[@dpr]] <url> <out-prefix> [step ...]
  step = wait:<seconds> | key:<Code>:<key>:<virtualKeyCode> | click:<x>:<y>
       | right:<x>:<y> | middle:<x>:<y>
       | reload | probe:<js expression> | shot:<name> | resize:WxH[@dpr] | canvas:WxH
       | insets:top,right,bottom,left | tap:x:y | altenter | fullscreen:on|off
       | throttle:factor | press:x:y | move:x:y | lift

Each press adds a finger. Move the latest finger, then lift all fingers.
For a dash while steering in the 874x402 touch arena, use e.g.
    press:188:193 move:240:212 wait:0.3 press:750:252 wait:0.1 shot:held \
        lift wait:0.16 shot:cooldown

Check the backing store and full-window CSS fit across a live resize:
    tools/web_smoke.py --size 2560x1440@2 <url> /tmp/check \
        wait:6 canvas:2560x1440 altenter wait:1 fullscreen:on \
        altenter wait:1 fullscreen:off resize:390x844@3 wait:1 canvas:1170x2532

Exercise touch hardware, asymmetric cutouts and rotation:
    tools/web_smoke.py --mobile --size 874x402@3 <url> /tmp/safe \
        insets:0,62,21,62 wait:6 canvas:1920x882 resize:402x874@3 \
        insets:62,0,34,0 wait:1 canvas:1080x2352

--size sets the viewport (default 1280x720@1); a window size worth
reproducing is the one a maximised Retina browser gives, 2560x1440@2.

The default steps walk the title, character select, weapon select, arena and
pause screens. Each run uses its own temporary Chrome profile. Use reload
to keep the profile within one scenario. Page problems fail the command.
"""
import base64
import fcntl
import json
import os
import select
import subprocess
import sys
import tempfile
import time

CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
WIDTH, HEIGHT = 1280, 720


def metrics(spec: str) -> tuple[int, int, float]:
    dims, _, ratio = spec.partition("@")
    width, height = (int(part) for part in dims.lower().split("x"))
    return width, height, float(ratio) if ratio else 1.0


def main() -> int:
    with tempfile.TemporaryDirectory(prefix="p0nic-smoke-") as profile:
        return smoke(profile)


def smoke(profile: str) -> int:
    args = sys.argv[1:]
    mobile = args[:1] == ["--mobile"]
    if mobile:
        args = args[1:]
    insets = (0, 0, 0, 0)
    width, height, dpr = WIDTH, HEIGHT, 1.0
    if args[:1] == ["--size"]:
        width, height, dpr = metrics(args[1])
        args = args[2:]
    url = args[0]
    out_prefix = args[1]
    steps = args[2:] or [
        "wait:6",
        "shot:title",
        "key:Enter:Enter:13",
        "wait:1.5",
        "shot:charselect",
        "key:Enter:Enter:13",
        "wait:1.5",
        "shot:weaponselect",
        "key:Enter:Enter:13",
        "wait:4",
        "shot:arena",
        "key:Escape:Escape:27",
        "wait:1",
        "shot:pause",
    ]

    # Chrome reads commands on fd 3 and writes events on fd 4. The child's
    # subprocess machinery claims fd 3 for its own error pipe before preexec_fn
    # runs, so every end is moved to a high descriptor first and only then
    # wired onto 3 and 4.
    def high(fd: int) -> int:
        moved = fcntl.fcntl(fd, fcntl.F_DUPFD, 10)
        os.close(fd)
        return moved

    to_child_r, to_child_w = (high(fd) for fd in os.pipe())
    from_child_r, from_child_w = (high(fd) for fd in os.pipe())

    def wire_fds() -> None:
        os.dup2(to_child_r, 3)
        os.dup2(from_child_w, 4)

    with open(f"{out_prefix}_chrome.log", "wb") as log:
        chrome = subprocess.Popen(
            [
                CHROME,
                "--headless=new",
                "--no-first-run",
                "--no-default-browser-check",
                f"--user-data-dir={profile}",
                "--disable-gpu",
                f"--window-size={width},{height}",
                "--remote-debugging-pipe",
                "about:blank",
            ],
            # The dup2 in preexec_fn runs before subprocess closes the other
            # descriptors, and 3 and 4 are not in any keep list, so closing has to
            # stay off or Chrome would find its pipe closed.
            close_fds=False,
            preexec_fn=wire_fds,
            stdout=subprocess.DEVNULL,
            stderr=log,
        )
    os.close(to_child_r)
    os.close(from_child_w)

    buffer = b""
    events: list[dict] = []

    def read_message() -> dict:
        nonlocal buffer
        while b"\0" not in buffer:
            chunk = os.read(from_child_r, 65536)
            if not chunk:
                raise EOFError("chrome closed the pipe")
            buffer += chunk
        raw, buffer = buffer.split(b"\0", 1)
        return json.loads(raw)

    next_id = 0

    def send(method, params=None, session=None):
        nonlocal next_id
        next_id += 1
        message: dict = {"id": next_id, "method": method}
        if params is not None:
            message["params"] = params
        if session is not None:
            message["sessionId"] = session
        os.write(to_child_w, json.dumps(message).encode() + b"\0")
        while True:
            reply = read_message()
            if reply.get("id") == next_id:
                if "error" in reply:
                    raise RuntimeError(f"{method}: {reply['error']}")
                return reply.get("result", {})
            events.append(reply)

    def pump(seconds: float) -> None:
        deadline = time.time() + seconds
        while True:
            remaining = deadline - time.time()
            if remaining <= 0:
                return
            ready, _, _ = select.select([from_child_r], [], [], remaining)
            if not ready:
                return
            try:
                events.append(read_message())
            except EOFError:
                return

    def shot(name: str, session: str) -> None:
        data = send("Page.captureScreenshot", {"format": "png"}, session)["data"]
        path = f"{out_prefix}_{name}.png"
        with open(path, "wb") as handle:
            handle.write(base64.b64decode(data))
        print(f"wrote {path} ({os.path.getsize(path)} bytes)")

    def key(code: str, label: str, virtual_key: int, session: str) -> None:
        for kind in ("rawKeyDown", "keyUp"):
            send(
                "Input.dispatchKeyEvent",
                {
                    "type": kind,
                    "code": code,
                    "key": label,
                    "windowsVirtualKeyCode": virtual_key,
                    "nativeVirtualKeyCode": virtual_key,
                },
                session,
            )

    def click(x: int, y: int, session: str, button: str) -> None:
        for kind in ("mousePressed", "mouseReleased"):
            send(
                "Input.dispatchMouseEvent",
                {"type": kind, "x": x, "y": y, "button": button, "clickCount": 1},
                session,
            )

    def probe(expression: str, session: str) -> None:
        result = send(
            "Runtime.evaluate",
            {"expression": expression, "returnByValue": True},
            session,
        )
        if "exceptionDetails" in result:
            raise RuntimeError(f"probe {expression} failed: {result['exceptionDetails']}")
        value = result.get("result", {}).get("value")
        print(f"probe {expression} = {json.dumps(value)}")

    def resize(width: int, height: int, dpr: float) -> None:
        send(
            "Emulation.setDeviceMetricsOverride",
            dict(width=width, height=height, deviceScaleFactor=dpr, mobile=mobile),
            session,
        )

    try:
        # Cover initial sizing as well as live resizes after startup.
        target = send("Target.createTarget", {"url": "about:blank"})["targetId"]
        session = send("Target.attachToTarget", {"targetId": target, "flatten": True})[
            "sessionId"
        ]
        send("Page.enable", session=session)
        send("Runtime.enable", session=session)
        send("Log.enable", session=session)
        if mobile:
            send(
                "Emulation.setTouchEmulationEnabled",
                {"enabled": True, "maxTouchPoints": 5},
                session,
            )
        resize(width, height, dpr)
        send("Emulation.setFocusEmulationEnabled", {"enabled": True}, session)
        send("Page.navigate", {"url": url}, session)

        fingers = []

        def lift():
            if not fingers:
                raise SystemExit("lift requires press first")
            send("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []}, session)
            fingers.clear()

        for step in steps:
            kind, _, rest = step.partition(":")
            if kind == "wait":
                pump(float(rest))
            elif kind == "resize":
                width, height, dpr = metrics(rest)
                resize(width, height, dpr)
            elif kind == "throttle":
                send("Emulation.setCPUThrottlingRate", {"rate": float(rest)}, session)
            elif kind == "insets":
                insets = tuple(map(int, rest.split(",")))
                values = dict(zip(("top", "right", "bottom", "left"), insets))
                send("Emulation.setSafeAreaInsetsOverride", {"insets": values}, session)
            elif kind in ("tap", "press", "move"):
                if kind == "tap" and fingers:
                    raise SystemExit("use press for another finger or lift before tap")
                if kind == "move" and not fingers:
                    raise SystemExit("move requires press first")
                x, y = map(int, rest.split(":"))
                if kind == "move":
                    fingers[-1].update(x=x, y=y)
                else:
                    fingers.append({"x": x, "y": y, "id": len(fingers) + 1})
                phase = "touchMove" if kind == "move" else "touchStart"
                send(
                    "Input.dispatchTouchEvent",
                    {"type": phase, "touchPoints": fingers},
                    session,
                )
                if kind == "tap":
                    pump(0.08)
                    lift()
            elif kind == "lift":
                lift()
            elif kind == "altenter":
                for action in ("rawKeyDown", "keyUp"):
                    send(
                        "Input.dispatchKeyEvent",
                        {
                            "type": action,
                            "key": "Enter",
                            "code": "Enter",
                            "modifiers": 1,
                            "windowsVirtualKeyCode": 13,
                        },
                        session,
                    )
            elif kind == "fullscreen":
                result = send(
                    "Runtime.evaluate",
                    {"expression": "!!document.fullscreenElement", "returnByValue": True},
                    session,
                )
                actual = result["result"].get("value")
                if rest not in ("on", "off") or actual != (rest == "on"):
                    raise RuntimeError(f"expected fullscreen {rest}, got {actual}")
            elif kind == "canvas":
                expression = """(() => {
                    const c = document.getElementById('mirui');
                    const r = c.getBoundingClientRect();
                    const safe = document.getElementById('safe-area').getBoundingClientRect();
                    return [r.left, r.top, c.clientWidth, c.clientHeight, c.width, c.height,
                            safe.left, safe.top, safe.right, safe.bottom];
                })()"""
                result = send(
                    "Runtime.evaluate",
                    {"expression": expression, "returnByValue": True},
                    session,
                )
                actual = result["result"].get("value")
                top, right, bottom, left = insets
                # A cutout may move the HUD but must never shrink the scene.
                expected = [
                    0, 0, width, height, *metrics(rest)[:2],
                    left, top, width - right, height - bottom,
                ]
                print(f"canvas, backing dimensions and safe bounds at DPR {dpr}: {actual}")
                if actual != expected:
                    raise RuntimeError(f"expected {expected}, got {actual}")
            elif kind == "reload":
                send("Page.reload", {"ignoreCache": True}, session)
            elif kind == "shot":
                shot(rest, session)
            elif kind == "key":
                code, label, virtual_key = rest.split(":")
                key(code, label, int(virtual_key), session)
            elif kind in ("click", "right", "middle"):
                x, y = (int(part) for part in rest.split(":"))
                click(x, y, session, "left" if kind == "click" else kind)
            elif kind == "probe":
                probe(rest, session)
            else:
                raise SystemExit(f"unknown step {step!r}")

        pump(0.3)
        send("Browser.close")
    finally:
        try:
            chrome.wait(timeout=10)
        except subprocess.TimeoutExpired:
            chrome.kill()
            chrome.wait()
        os.close(to_child_w)
        os.close(from_child_r)

    problems = 0
    for event in events:
        method = event.get("method")
        params = event.get("params", {})
        if method == "Runtime.consoleAPICalled":
            text = " ".join(
                str(arg.get("value", arg.get("description", ""))) for arg in params["args"]
            )
            print(f"console.{params['type']}: {text[:400]}")
            if params["type"] in ("error", "warning"):
                problems += 1
        elif method == "Runtime.exceptionThrown":
            print(f"exception: {json.dumps(params['exceptionDetails'])[:600]}")
            problems += 1
        elif method == "Log.entryAdded":
            entry = params["entry"]
            print(f"log.{entry['level']}: {entry['text'][:400]}")
            if entry["level"] == "error":
                problems += 1
    print(f"page problems: {problems}")
    return int(problems != 0)


if __name__ == "__main__":
    raise SystemExit(main())
