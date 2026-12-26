#!/usr/bin/python3
"""Refits the survey's cost model (bake/src/cost.in) to a verbose parity run: parity.py -v | fit.py"""
import os, re, sys
import numpy as np
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
rows = [[int(v) for v in re.findall(r"\d+", l)[1:]] for l in sys.stdin if re.match(r"\d+ \d+ \[", l)]
a = np.array(rows, float)
X, y = np.c_[np.ones(len(a)), a[:, 1:]], a[:, 0]
# Cycles counted by hand from the assembly; the fit may only bend them.
prior = np.array([9000, 21, 210, 150, 200, 110, 52, 29, 33, 12.0])
D = np.diag(6e3 / prior) * np.sqrt(len(a)) / 6
c = prior + np.linalg.solve(X.T @ X + D @ D, X.T @ (y - X @ prior))
err = X @ c - y
open(f"{root}/bake/src/cost.in", "w").write("[" + ", ".join(f"{v:.1f}" for v in c) + "]\n")
print("cost:", dict(zip("base steps events flats walls bounds edge wall flat haze".split(), c.round(1))))
print(f"error: rms {err.std():.0f}, worst under-estimate {-err.min():.0f}")
