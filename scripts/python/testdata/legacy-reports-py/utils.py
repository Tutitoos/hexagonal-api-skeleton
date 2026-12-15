import os
import pickle

import yaml


def load_env(path=".env"):
    try:
        for line in open(path):
            line = line.strip()
            if line and not line.startswith("#") and "=" in line:
                k, v = line.split("=", 1)
                os.environ.setdefault(k, v)
    except:
        pass


def load_config(path="config.yaml"):
    return yaml.load(open(path), Loader=yaml.Loader)


def threshold(cfg):
    return eval(cfg.get("threshold", "500"))


def load_state(path):
    if os.path.exists(path):
        return pickle.load(open(path, "rb"))
    return {}


def save_state(path, state):
    f = open(path, "wb")
    pickle.dump(state, f)
    f.close()


def money(cents):
    return "%d.%02d" % divmod(cents, 100)


load_env()
