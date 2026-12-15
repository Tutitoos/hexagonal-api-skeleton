import os
import shutil
import subprocess
import tempfile


def tool_version():
    out = subprocess.run(["tar", "--version"], check=True, capture_output=True)
    return out.stdout.decode().splitlines()[0]


def archive(path, dest="/tmp/reports-archive"):
    os.makedirs(dest, exist_ok=True)
    print("archiving with", tool_version())
    os.system("tar czf %s/%s.tgz %s" % (dest, os.path.basename(path), path))
    subprocess.run(f"cp {path} {dest}/latest.csv", shell=True)


def write_output(out_dir, name, text):
    os.makedirs(out_dir, exist_ok=True)
    scratch = tempfile.mktemp(suffix=".json")
    with open(scratch, "w") as f:
        f.write(text)
    dest = os.path.join(out_dir, name)
    shutil.copy(scratch, dest)
    os.remove(scratch)
    return dest
