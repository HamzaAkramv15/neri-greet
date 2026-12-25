# The session wrapper under a real terminal (pty): Ctrl+C is ignored, SIGTERM stops niri through its unit. Stand-ins for niri-session and systemctl.
# python3 tools/test-session.py ./neri-session   (prints PASS)
import os, pty, time, signal, tempfile, sys
d = tempfile.mkdtemp()
log = os.path.join(d, "log")
open(os.path.join(d, "niri-session"), "w").write(f'#!/bin/sh\necho started >> {log}\necho "noise on stdout"\necho "noise on stderr" >&2\nwhile [ ! -f {d}/stop ]; do sleep 0.2; done\necho ended >> {log}\n')
open(os.path.join(d, "systemctl"), "w").write(f'#!/bin/sh\necho "systemctl $@" >> {log}\ntouch {d}/stop\n')
for f in ("niri-session", "systemctl"):
    os.chmod(os.path.join(d, f), 0o755)
env = dict(os.environ, PATH=d + ":" + os.environ["PATH"], HOME=d)
pid, fd = pty.fork()
if pid == 0:
    os.execvpe("sh", ["sh", sys.argv[1]], env)
time.sleep(1.0)
os.write(fd, b"\x03")          # Ctrl+C typed on the login terminal
time.sleep(0.8)
alive = os.waitpid(pid, os.WNOHANG) == (0, 0)
print("after Ctrl+C: wrapper alive =", alive, "| log =", open(log).read().split())
os.kill(pid, signal.SIGTERM)    # the login session is told to end
time.sleep(1.5)
done = os.waitpid(pid, os.WNOHANG)[0] == pid
print("after SIGTERM: wrapper gone =", done, "| log =", open(log).read().split("\n")[:-1])
import select
shown = b""
while select.select([fd], [], [], 0.2)[0]:
    try:
        chunk = os.read(fd, 4096)
    except OSError:
        break
    if not chunk:
        break
    shown += chunk
quiet = b"noise" not in shown
kept = os.path.exists(os.path.join(d, ".local/state/neri/session.log")) and "noise on stderr" in open(os.path.join(d, ".local/state/neri/session.log")).read()
print("nothing of niri-session on the terminal =", quiet, "| kept in the log =", kept)
print("PASS" if alive and done and quiet and kept and "systemctl --user stop niri.service" in open(log).read() else "FAIL")

# the guard before niri starts: it runs first, and a guard that fails or hangs never keeps the login from starting
import subprocess, shutil
def guard_case(name, body, timeout):
    h = tempfile.mkdtemp()
    os.makedirs(os.path.join(h, ".local/bin"))
    glog = os.path.join(h, "order")
    open(os.path.join(h, ".local/bin/neri-shell"), "w").write(f'#!/bin/sh\necho "guard $@" >> {glog}\n{body}\n')
    os.chmod(os.path.join(h, ".local/bin/neri-shell"), 0o755)
    open(os.path.join(h, "niri-session"), "w").write(f'#!/bin/sh\necho niri-started >> {glog}\n')
    os.chmod(os.path.join(h, "niri-session"), 0o755)
    e = dict(os.environ, HOME=h, PATH=h + ":" + os.environ["PATH"], NERI_GUARD_TIMEOUT=str(timeout))
    t0 = time.time()
    subprocess.run(["sh", sys.argv[1]], env=e, timeout=30, stdin=subprocess.DEVNULL)
    took = time.time() - t0
    order = open(glog).read().split("\n")[:-1]
    shutil.rmtree(h, ignore_errors=True)
    return order, took
o1, _ = guard_case("ok", "exit 0", 5)
o2, _ = guard_case("fails", "exit 3", 5)
o3, t3 = guard_case("hangs", "sleep 60", 2)
ok = o1 == ["guard niri guard", "niri-started"] and o2 == ["guard niri guard", "niri-started"] and o3 == ["guard niri guard", "niri-started"] and t3 < 8
print("guard first:", o1, "| guard fails, niri still starts:", o2[-1] == "niri-started", "| guard hangs, niri starts after the limit:", o3[-1] == "niri-started", f"({t3:.1f}s)")
print("PASS (guard)" if ok else "FAIL (guard)")
