"""Installs a dial program on the keyboard's dial. EVERY RUN WITH --install NEEDS THE OWNER'S YES FIRST.

    python install.py <folder with the images> stock            checks the files, sends nothing
    python install.py <folder with the images> stock --install  installs Mountain's own dial program
    python install.py <folder with the images> dash --install   installs ours

Order: Mountain's own goes first, to prove the route. Ours is refused until that has worked.

Rules this file must keep, all from reading Mountain's keyboard program (see README.md):
- The keyboard writes to whatever part was chosen last. So the dial is chosen, read back and asked
  who it is, right before the start. Any doubt stops the run before anything is written.
- After a "busy" the keyboard takes the next report as a question, after a "done" as data. So a
  report goes out only when the last answer is known, and a lost answer stops the run.
- Until the last block the dial only fills a spare place. Stopping early leaves its program alone.
"""
import ctypes
import hashlib
import json
import signal
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))  # python -I leaves it out
from build import LIMIT, stock
from check import problems

DIAL = 1  # 0 is the keyboard itself, 2 the numpad, 3 and 4 pictures
CHOOSE, CHOSEN, START, STATUS = 0x21, 0x22, 0x10, 0x80
DONE, BUSY = 0xFA, 0xFB
# Versions 2, 3 and 4, each tried on a real dial. They may go back without check.py, which knows only the
# calls that the newest version changes.
OLDER = (
    "ea7339267f372f11300e8e05b6fbd8509f117577b9166e326d65f76b07b784eb",
    "a8491ab4813f36b749e5b4b02f34c97e6d2eba11e110806f11f345cbade1e3d4",
    "e31055e4444c622e68b1ebcbbfeb8413dfaccad56cc99aa4700a061daeac9a58",
)
CAIRN = Path.home() / "Apps/cairn/dial.json"  # where Cairn looks for the version, see src/flash.rs
WHO, VERSION = bytes([0x0B, 0x06, 0x1F, 0x7A]), 0x24  # what the dial says about itself
PAUSE = 0.01  # between questions: the keyboard must have taken the last one, see README.md
RIVALS = ("cairn.exe", "basecamp.service.exe", "base camp.exe", "basecamp.ui.exe")


class Stopped(Exception):
    """The run ended before the dial took the program."""


class Refused(Stopped):
    """The dial has all of it and said no."""


class Installer:
    def __init__(self, channel, say=print, sleep=time.sleep):
        self.channel, self.say, self.sleep = channel, say, sleep
        self.last_sent = False  # the dial may have the whole program

    def ask(self, *command, wait=PAUSE):
        """Sends a command and gives the answer, which must be to this command."""
        self.channel.put(bytes([0xAA, 0x55, *command]))
        self.sleep(wait)
        answer = self.channel.get()
        if answer[:3] != bytes([0xAA, 0x55, command[0]]):
            raise Stopped(f"The answer to {command[0]:#04x} is to something else: {answer[:8].hex(' ')}")
        return answer

    def choose_dial(self):
        """Chooses the dial, and reads back that it is the dial."""
        if self.ask(CHOOSE, DIAL)[3] != DONE:
            raise Stopped("The keyboard does not see the dial.")
        answer = self.ask(CHOSEN)
        if answer[3] != DONE or answer[4] != DIAL:
            raise Stopped(f"The keyboard has part {answer[4]} chosen, not the dial.")

    def check_dial(self):
        """The dial itself must answer, with the name and version of its program."""
        self.choose_dial()
        for _ in range(50):
            answer = self.ask(STATUS)
            if answer[3] == DONE:
                break
            if answer[3] != BUSY:
                raise Stopped(f"The dial's state is unknown: {answer[:10].hex(' ')}")
        else:
            raise Stopped("The dial does not answer.")
        if answer[4:8] != WHO or answer[8:10] != bytes([VERSION, 0]):
            raise Stopped(f"This is not a dial with program version 24: {answer[4:10].hex(' ')}")

    def start(self, image):
        size, total = len(image), sum(image) & 0xFFFF
        if size > LIMIT or total == 0:
            raise Stopped("The dial would not take this image.")
        for _ in range(5):
            self.check_dial()
            self.choose_dial()
            answer = self.ask(START, *size.to_bytes(3, "little"), *total.to_bytes(2, "little"), wait=0.11)
            if answer[3] == DONE:
                return total
            if answer[3] != BUSY:
                break
            self.sleep(0.5)  # a key is held down, or the dial is in use
        raise Stopped("The keyboard does not start. Do not touch the keys or the dial, and try again.")

    def block(self, data, before, wait):
        """Sends one block and waits until the dial has it. Gives the last answer."""
        after, end = before + len(data), wait
        self.channel.put(data)
        while end > 0:
            self.sleep(PAUSE)
            end -= PAUSE
            answer = self.channel.get()
            count = int.from_bytes(answer[4:7], "little")
            if answer[:3] != bytes([0xAA, 0x55, START]):
                raise Stopped(f"An unknown answer: {answer[:10].hex(' ')}")
            if answer[3] == DONE and count == after:
                return answer
            if answer[3] == BUSY:
                self.channel.put(data)  # taken as a question, not as data
            elif not (answer[3] == DONE and count == before):  # that one is the answer from before: look again
                raise Stopped(f"The dial lost its place at {before}: {answer[:10].hex(' ')}")
        raise Stopped(f"The dial stopped answering at {before}.")

    def install(self, image):
        total = self.start(image)
        self.sleep(0.12)
        for at in range(0, len(image), 64):
            last = at + 64 >= len(image)
            self.last_sent = at + 128 >= len(image)  # one early: a block taken twice can complete the program
            answer = self.block(image[at : at + 64], at, 20 if last or at == 0 else 5)
            if at % 5120 == 0:
                self.say(f"{at * 100 // len(image)} %")
        if answer[7:9] != total.to_bytes(2, "little") or answer[9] != DONE:
            raise Refused(f"The dial did not accept the program: {answer[:10].hex(' ')}")

    def back(self):
        """True once the dial answers again after its restart."""
        for _ in range(30):
            self.sleep(1)
            try:
                self.check_dial()
                return True
            except (Stopped, OSError):
                pass
        return False


def read_images(folder, which):
    """The image to send. Only two are allowed: Mountain's own, and ours if it has passed its tests."""
    before = stock(folder / "dial-stock.bin")
    if which == "stock":
        return before
    image = (folder / "dial-dash.bin").read_bytes()
    digest = hashlib.sha256(image).hexdigest()
    found = [] if digest in OLDER else problems(before, image)
    if found:
        raise SystemExit("\n".join(found))
    tested = folder / "tested.txt"
    if not tested.exists() or tested.read_text().strip() != digest:
        raise SystemExit("This image has not passed test_dash.py. Run that first.")
    return image


def rivals(listing=None):
    """Programs that talk to the keyboard and must be closed first."""
    if listing is None:
        listing = subprocess.run(["tasklist", "/fo", "csv", "/nh"], capture_output=True, text=True, check=True).stdout
    names = {line.split('","')[0].strip('"').lower() for line in listing.splitlines()}
    return sorted(names & set(RIVALS))


def version(which, image):
    """Which version of ours an image is, 0 for Mountain's own. The newest is the one that is not in OLDER."""
    digest = hashlib.sha256(image).hexdigest()
    return 0 if which == "stock" else 2 + (OLDER.index(digest) if digest in OLDER else len(OLDER))


def tell_cairn(file, program):
    """Writes down what is on the dial, as nobody can ask it. The rest of the file is Cairn's own."""
    if not file or not file.parent.exists():
        return
    try:
        known = json.loads(file.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        known = {}
    file.write_text(json.dumps({**known, "program": program}), encoding="utf-8")


def run(folder, which, install, open_channel, sleep=time.sleep, listing=None, say=print, cairn=None):
    """The whole run. Gives 0 when the dial is back with the new program. `cairn` is the file that tells Cairn of it."""
    image, log = read_images(folder, which), folder / "install.log"
    say(f"The {which} image is good: {len(image)} bytes.")
    if not install:
        say("Check only. Nothing was sent.")
        return 0
    if which == "dash" and not (log.exists() and "stock good" in log.read_text()):
        say("Refused: Mountain's own program must go first, to prove the route.")
        return 1
    open_programs = rivals(listing)
    if open_programs:
        say("Refused: quit these first: " + ", ".join(open_programs))
        return 1

    def note(result):
        with log.open("a", encoding="utf-8") as file:
            file.write(f"{time.strftime('%d/%m/%Y %H:%M:%S')} {which} {result}\n")

    installer = Installer(open_channel(), say, sleep)
    try:
        note("started")
        installer.install(image)
    except (Stopped, OSError) as error:
        note(f"stopped: {error}")
        say(f"Stopped: {error}")
        if installer.last_sent and not isinstance(error, Refused):
            tell_cairn(cairn, 0)
            say("The last block was out, so the dial may be changing its program. Leave the keyboard plugged in for two minutes.")
        else:
            say("The dial still has its old program. Unplug the keyboard and plug it in again before anything else.")
        return 1
    say("The dial has the program and restarts. Leave the keyboard plugged in.")
    if not installer.back():
        note("not back")
        tell_cairn(cairn, 0)
        say("The dial has not come back in 30 seconds. Leave the keyboard plugged in and do nothing else yet.")
        return 1
    note("good")
    tell_cairn(cairn, version(which, image))
    say("The dial is back and answers. Unplug the keyboard and plug it in again: that brings the key lights back.")
    return 0


def main():
    if len(sys.argv) not in (3, 4) or sys.argv[2] not in ("stock", "dash") or sys.argv[3:] not in ([], ["--install"]):
        raise SystemExit(__doc__)
    install = sys.argv[3:] == ["--install"]

    def open_channel():
        from usb import Channel

        signal.signal(signal.SIGINT, signal.SIG_IGN)  # Ctrl+C must not cut a transfer in two
        ctypes.windll.kernel32.SetThreadExecutionState(0x80000001)  # nor may the PC go to sleep
        return Channel()

    raise SystemExit(run(Path(sys.argv[1]), sys.argv[2], install, open_channel, cairn=CAIRN))


if __name__ == "__main__":
    main()
