"""A folder for one run of a test. It goes at the end, and what a run has left that was killed goes with the next one."""
import glob, os, shutil, tempfile


def folder(what):
    for old in glob.glob(f"{tempfile.gettempdir()}/holds-made-*"):
        whose = old.split("-made-")[1].split("-")[0]
        if whose.isdigit() and not os.path.exists(f"/proc/{whose}"):
            shutil.rmtree(old, ignore_errors=True)
    return tempfile.TemporaryDirectory(prefix=f"holds-made-{os.getpid()}-{what}-")
