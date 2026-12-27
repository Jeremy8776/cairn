"""Runs each test of a file in a process of its own, ten at a time."""
import subprocess
import sys
import unittest
from concurrent.futures import ThreadPoolExecutor


def everything(file, module, images):
    """Prints a line per test. True if all are good."""
    names = [test.id().split(".", 1)[1] for group in unittest.TestLoader().loadTestsFromModule(module) for test in group]

    def one(name):
        done = subprocess.run([sys.executable, *(["-I"] if sys.flags.isolated else []), file, str(images), name], capture_output=True, text=True)
        print("good" if done.returncode == 0 else "BAD ", name, "" if done.returncode == 0 else "\n" + done.stderr, flush=True)
        return done.returncode == 0

    with ThreadPoolExecutor(10) as pool:
        good = list(pool.map(one, names))
    print(f"{sum(good)} of {len(good)} tests are good.")
    return all(good)
