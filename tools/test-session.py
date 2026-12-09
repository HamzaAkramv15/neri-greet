# The session wrapper under a real terminal (pty): Ctrl+C is ignored, SIGTERM stops niri through its unit. Stand-ins for niri-session and systemctl.
# python3 tools/test-session.py ./neri-session   (prints PASS)
import os, pty, time, signal, tempfile, sys
d = tempfile.mkdtemp()
log = os.path.join(d, "log")
open(os.path.join(d, "niri-session"), "w").write(f'#!/bin/sh\necho started >> {log}\nwhile [ ! -f {d}/stop ]; do sleep 0.2; done\necho ended >> {log}\n')
open(os.path.join(d, "systemctl"), "w").write(f'#!/bin/sh\necho "systemctl $@" >> {log}\ntouch {d}/stop\n')
for f in ("niri-session", "systemctl"):
    os.chmod(os.path.join(d, f), 0o755)
env = dict(os.environ, PATH=d + ":" + os.environ["PATH"])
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
print("PASS" if alive and done and "systemctl --user stop niri.service" in open(log).read() else "FAIL")
